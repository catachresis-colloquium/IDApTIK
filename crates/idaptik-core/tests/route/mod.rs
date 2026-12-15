//! The route driver: plays a floor end to end, both seats, like a person
//! would rather than like a replay. Walk towards a spot; when a closed door is
//! in the way, the hacker asks for a hold on it; hold interact where something
//! needs holding; ride a lift when the way goes up or down. Every leg gives up
//! loudly after a generous tick budget rather than hanging.
//!
//! Shared by the route tests (`played_floor_routes`, `ums_two_storey`); not
//! every test file uses every leg.

#![allow(dead_code)]

use idaptik_core::scenario::command::{Button, Command, PivotTarget, RunConfig, fold};
use idaptik_core::scenario::common::{ExtractMethod, Outcome};
use idaptik_core::scenario::constants as c;
use idaptik_core::scenario::definition::ScenarioDefinition;
use idaptik_core::scenario::event::Event;
use idaptik_core::scenario::rooftop::{FRONT_DOOR, KITCHEN_LIGHT};
use idaptik_core::scenario::signal::sim::SignalEvent;
use idaptik_core::scenario::state::Place;
use idaptik_core::scenario::tuning::ActionKind;
use idaptik_core::scenario::{Buttons, GhostLobbySim};

pub const SEED: u32 = 7;
/// Ticks any one leg may take before the route is declared broken.
pub const LEG_BUDGET: u32 = 60 * 90;
/// How close a door must be ahead before the hacker asks for it.
pub const DOOR_AHEAD: f64 = 70.0;

/// One run of the played floor, both seats driven.
pub struct Route {
    pub sim: GhostLobbySim,
    pub held: Buttons,
    pub events: Vec<Event>,
    /// Whether the hacker opens doors in the infiltrator's way.
    pub hacker_doors: bool,
    /// Ticks since the hacker last asked for a door.
    pub since_ask: u32,
}

impl Route {
    pub fn new(def: ScenarioDefinition) -> Self {
        Self::with_seed(def, SEED)
    }

    pub fn with_seed(def: ScenarioDefinition, seed: u32) -> Self {
        let sim = GhostLobbySim::new(def, RunConfig::standard(), seed).expect("valid");
        Self {
            sim,
            held: Buttons::default(),
            events: Vec::new(),
            hacker_doors: false,
            since_ask: u32::MAX,
        }
    }

    pub fn ended(&self) -> bool {
        self.sim.state().ended
    }

    /// One tick with `cmds`.
    pub fn tick(&mut self, cmds: &[Command]) {
        let out = self.sim.tick(&fold(cmds, &mut self.held));
        self.events.extend(out);
        self.since_ask = self.since_ask.saturating_add(1);
    }

    pub fn button(&mut self, button: Button, down: bool) {
        self.tick(&[Command::SetButton { button, down }]);
    }

    /// The hacker logs into the bridge, so the floor answers.
    pub fn hacker_on_the_bridge(&mut self) {
        self.tick(&[Command::Pivot {
            target: PivotTarget::Bridge,
        }]);
        self.hacker_doors = true;
    }

    pub fn centre(&self) -> f64 {
        self.sim.state().player.x + self.sim.definition().player.w / 2.0
    }

    /// The closed door between the infiltrator and `x`, if one is close. Only
    /// on the floor: from the roof every door is two storeys down.
    pub fn door_in_the_way(&self, x: f64) -> bool {
        if self.sim.state().player.place != Place::Floor {
            return false;
        }
        let cx = self.centre();
        self.sim.state().doors.iter().any(|d| {
            let ahead = if x > cx {
                d.x > cx && d.x - cx < DOOR_AHEAD
            } else {
                d.x < cx && cx - d.x < DOOR_AHEAD
            };
            ahead && d.open <= 0.0 && !d.unlocked
        })
    }

    /// Walk until the body's centre is within `reach` of `x`.
    pub fn walk_to(&mut self, x: f64, reach: f64) {
        for _ in 0..LEG_BUDGET {
            if self.ended() {
                return;
            }
            let cx = self.centre();
            if (cx - x).abs() <= reach {
                self.button(Button::Right, false);
                self.button(Button::Left, false);
                return;
            }
            let (go, stop) = if cx < x {
                (Button::Right, Button::Left)
            } else {
                (Button::Left, Button::Right)
            };
            let mut cmds = vec![
                Command::SetButton {
                    button: go,
                    down: true,
                },
                Command::SetButton {
                    button: stop,
                    down: false,
                },
            ];
            // The hacker sees the door coming and holds it, once every half
            // second at most (the action has a cooldown of its own).
            if self.hacker_doors && self.door_in_the_way(x) && self.since_ask > 30 {
                cmds.push(Command::Uplink {
                    kind: ActionKind::Door,
                });
                self.since_ask = 0;
            }
            self.tick(&cmds);
        }
        panic!(
            "never reached x {x} (at {:.0}, t {:.1})",
            self.centre(),
            self.sim.state().t
        );
    }

    /// Hold interact for `ticks`, or until `done` says so.
    pub fn hold_interact_until(&mut self, ticks: u32, done: impl Fn(&GhostLobbySim) -> bool) {
        self.button(Button::Interact, true);
        for _ in 0..ticks {
            if self.ended() || done(&self.sim) {
                break;
            }
            self.tick(&[]);
        }
        self.button(Button::Interact, false);
    }

    pub fn press_interact(&mut self) {
        self.tick(&[
            Command::SetButton {
                button: Button::Interact,
                down: true,
            },
            Command::Interact,
        ]);
        self.button(Button::Interact, false);
    }

    pub fn idle(&mut self, ticks: u32) {
        for _ in 0..ticks {
            if self.ended() {
                return;
            }
            self.tick(&[]);
        }
    }

    // --- the legs every route is made of ----------------------------------------

    /// Roof to street by the rope.
    pub fn abseil(&mut self) {
        let top = self
            .sim
            .definition()
            .exterior
            .as_ref()
            .expect("roof")
            .rope
            .top_x;
        self.walk_to(top, 4.0);
        self.press_interact();
        for _ in 0..LEG_BUDGET {
            if self.sim.state().player.place == Place::Floor {
                return;
            }
            self.tick(&[]);
        }
        panic!("never reached the street");
    }

    /// Roof to the laundry by the hatch.
    pub fn drop_through_the_hatch(&mut self) {
        let hatch = self
            .sim
            .definition()
            .exterior
            .as_ref()
            .expect("roof")
            .hatches[0]
            .x;
        self.walk_to(hatch, 4.0);
        self.press_interact();
        self.idle(90);
        assert!(!self.sim.infiltrator_outside(), "the hatch let us in");
    }

    /// From the street, pick the front door's lock and step in.
    pub fn pick_the_front_door(&mut self) {
        let door = self
            .sim
            .state()
            .doors
            .iter()
            .find(|d| d.id.as_str() == FRONT_DOOR)
            .expect("front door")
            .x;
        // The hacker keeps their hands off this door: the lock is the point.
        let hacker_doors = std::mem::replace(&mut self.hacker_doors, false);
        self.walk_to(door - c::PICK_REACH * 0.5, 6.0);
        let budget = (c::PICK_TIME * 60.0) as u32 + 60;
        self.hold_interact_until(budget, |sim| {
            sim.state()
                .doors
                .iter()
                .any(|d| d.id.as_str() == FRONT_DOOR && d.unlocked)
        });
        assert!(
            self.saw(|e| matches!(e, Event::FrontDoorPicked)),
            "picked (centre {:.1}, door {door:.1}, lockpick {:.2}, place {:?})",
            self.centre(),
            self.sim.state().player.lockpick,
            self.sim.state().player.place
        );
        self.hacker_doors = hacker_doors;
    }

    /// Peel the contact note off the fridge.
    pub fn take_the_note(&mut self) {
        let x = self.sim.state().note.x;
        self.walk_to(x, 20.0);
        let budget = (c::NOTE_HOLD * 60.0) as u32 + 60;
        self.hold_interact_until(budget, |sim| sim.state().player.has_note);
        assert!(self.sim.state().player.has_note, "the note was taken");
    }

    /// Out of the service exit: the exit counts the body's left edge from a
    /// line short of the exit room's far wall (`EXIT_X` on the canonical
    /// floor), so walk the centre half a body past it.
    pub fn leave_by_the_service_exit(&mut self) {
        let def = self.sim.definition();
        let far_wall = def
            .rooms
            .iter()
            .find(|r| {
                Some(r.id.as_str())
                    == def
                        .objectives
                        .iter()
                        .find(|o| o.kind == idaptik_core::scenario::definition::ObjectiveKind::Exit)
                        .and_then(|o| o.room.as_ref().map(|x| x.as_str()))
                        .or(Some("exit"))
            })
            .expect("an exit room")
            .right();
        let exit_x = far_wall - (c::WORLD_WIDTH - c::EXIT_X);
        let w = def.player.w;
        self.walk_to(exit_x + w / 2.0 + 4.0, 2.0);
    }

    /// Search the laundry for the chute, then go down it.
    pub fn leave_by_the_chute(&mut self) {
        let chute = self.sim.state().chute.x;
        self.walk_to(chute - c::CHUTE_SEARCH_OFF, 10.0);
        let budget = (c::CHUTE_HOLD * 60.0) as u32 + 60;
        self.hold_interact_until(budget, |sim| sim.state().chute.revealed);
        self.walk_to(chute, 10.0);
        self.press_interact();
    }

    /// Walk to the lift's stop on this storey, call it if it is elsewhere,
    /// board it, and ride it to its next stop.
    pub fn ride_the_lift(&mut self) {
        let (stop, lift) = {
            let def = self.sim.definition();
            let storey = def.storey_at(self.centre()).expect("standing on a storey");
            def.lifts
                .iter()
                .enumerate()
                .find_map(|(l, lift)| {
                    lift.stops
                        .iter()
                        .find(|s| def.storey(&s.storey) == Some(storey))
                        .map(|s| (s.x, l))
                })
                .expect("a lift stops on this storey")
        };
        self.walk_to(stop, 6.0);
        let mut boarded = false;
        for _ in 0..LEG_BUDGET {
            if self.ended() {
                return;
            }
            if matches!(self.sim.state().player.place, Place::Lift { .. }) {
                boarded = true;
                break;
            }
            if self.sim.state().lifts[lift].idle() {
                self.press_interact();
            } else {
                self.tick(&[]);
            }
        }
        assert!(boarded, "never got into the lift");
        for _ in 0..LEG_BUDGET {
            if self.ended() || self.sim.state().player.place == Place::Floor {
                return;
            }
            self.tick(&[]);
        }
        panic!("the lift never arrived");
    }

    // --- what happened ------------------------------------------------------------

    pub fn saw(&self, pred: impl Fn(&Event) -> bool) -> bool {
        self.events.iter().any(pred)
    }

    pub fn extracted(&self) -> Option<ExtractMethod> {
        self.events.iter().find_map(|e| match e {
            Event::Extracted { method } => Some(*method),
            _ => None,
        })
    }

    pub fn kitchen_lit_by_a_wire(&self) -> bool {
        self.saw(|e| {
            matches!(e, Event::Signal { signal: SignalEvent::Switched { device, on: true } }
                if device.as_str() == KITCHEN_LIGHT)
        })
    }

    pub fn assert_got_out(&self, how: ExtractMethod) {
        let debrief = self.sim.debrief();
        assert_eq!(
            self.extracted(),
            Some(how),
            "ended {:?} at t {:.1}",
            debrief.as_ref().map(|d| d.reason),
            self.sim.state().t
        );
        let d = debrief.expect("debrief");
        assert!(d.success);
        assert_eq!(d.reason, Outcome::Extracted);
    }
}
