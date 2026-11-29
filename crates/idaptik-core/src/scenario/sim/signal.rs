//! Hosting the floor's signal network (ADR-0012) inside the Ghost Lobby run.
//!
//! The network itself lives in [`crate::scenario::signal`]; this is the seam
//! that feeds it the world and applies what it decides:
//!
//! * **Readout** — doors open, rooms lit, the vacuum on its route, cameras
//!   with anyone (the infiltrator or Billy) in frame, sensors with anyone in
//!   their room.
//! * **Access** — from where each seat is acting, and so by what means: on
//!   foot, the infiltrator works by hand the devices in the room they stand in
//!   and doors within arm's reach; seated at a wiring console they work,
//!   remotely, whatever the console's session reaches; the hacker works,
//!   remotely, devices whose node is reachable from the host they are acting
//!   from (or that they stand on). By hand costs time, remotely bandwidth.
//! * **Effects** — a door with a signal on its input is held open; a wired
//!   light is lit only while its signal is on, and a dark room hides the
//!   infiltrator from cameras and Billy; a trigger into the vacuum routes it.
//!
//! A floor with no signal network takes none of these paths, so every existing
//! replay is unchanged.

use super::GhostLobbySim;
use crate::netsim::Effect;
use crate::netsim::access::can_reach;
use crate::scenario::agents::apply_effects;
use crate::scenario::common::BillyMode;
use crate::scenario::event::Event;
use crate::scenario::floor_graph::{VACUUM_NODE_ID, camera_node_id, door_node_id, light_node_id};
use crate::scenario::mathf::TICK_DT;
use crate::scenario::signal::sim::{
    Access, Readout, Seat, SignalCommand, SignalDenyReason, SignalEvent, SignalOp,
};
use crate::scenario::signal::{SignalKind, Via};

/// How close (world units) the infiltrator must stand to a door to work its
/// panel, from either side.
pub const DOOR_REACH: f64 = 60.0;

impl GhostLobbySim {
    /// Which devices each seat can touch right now, and by what means.
    pub fn signal_access(&self) -> Access {
        let mut access = Access::default();
        let Some(net) = &self.def.signal else {
            return access;
        };
        let here = Self::room_id_at(&self.def, self.state.player.x);
        let cx = self.state.player.x + self.def.player.w / 2.0;
        let hacker = &self.state.agents.hacker;
        let from = hacker.vantage_ip();
        let infiltrator = &self.state.agents.infiltrator;
        // Seated at a console that can wire, the infiltrator works through it
        // whatever their own session reaches from where they sit; on foot,
        // with their hands.
        let at_wiring_console = self.state.using_console.as_ref().is_some_and(|id| {
            self.def.consoles.iter().any(|con| {
                &con.id == id
                    && con
                        .caps
                        .contains(&crate::scenario::definition::ConsoleCap::Wiring)
            })
        });
        for d in &net.devices {
            let in_room = here.is_some() && d.room.as_deref() == here;
            let at_door = d.kind == SignalKind::Door
                && d.node.as_ref().is_some_and(|node| {
                    self.def.doors.iter().any(|door| {
                        door_node_id(door.id.clone()) == *node && (door.x - cx).abs() <= DOOR_REACH
                    })
                });
            let via_console = at_wiring_console
                && d.node
                    .as_ref()
                    .and_then(|node| self.graph.node(node))
                    .is_some_and(|n| can_reach(&self.graph, infiltrator.vantage_ip(), n.ip));
            if at_wiring_console {
                if via_console {
                    access.infiltrator.insert(d.id.clone(), Via::Remote);
                }
            } else if !d.hidden && (in_room || at_door) {
                access.infiltrator.insert(d.id.clone(), Via::Hand);
            }
            let reachable = d
                .node
                .as_ref()
                .and_then(|node| self.graph.node(node))
                .is_some_and(|n| hacker.stands_on(n.ip) || can_reach(&self.graph, from, n.ip));
            if reachable {
                access.hacker.insert(d.id.clone(), Via::Remote);
            }
        }
        access
    }

    /// Billy's centre x and room, while he is inside the building.
    fn billy_inside(&self) -> Option<(f64, &str)> {
        let b = &self.state.billy;
        if b.mode == BillyMode::Offsite || b.riding.is_some() || self.billy_outside() {
            return None;
        }
        let x = b.x + self.def.billy.w / 2.0;
        Self::room_id_at(&self.def, x).map(|room| (x, room))
    }

    /// The infiltrator's room, while they are inside the building.
    fn infiltrator_room(&self) -> Option<&str> {
        if self.infiltrator_outside() {
            return None;
        }
        Self::room_id_at(&self.def, self.state.player.x)
    }

    /// Whether camera `i` has anyone in frame: the infiltrator (who can hide
    /// from it) or Billy. Nothing while the floor is dark, the camera's own
    /// room is dark, or its feed is looped or dead.
    fn camera_sees_anyone(&self, i: usize) -> bool {
        let s = &self.state;
        if s.camera_lockout > 0.0 || s.lights_flicker > 0.0 {
            return false;
        }
        let Some(cam) = self.def.cameras.get(i) else {
            return false;
        };
        self.camera_sees_player(i)
            || self
                .billy_inside()
                .is_some_and(|(x, room)| self.camera_frames(i, x, room))
                && !self.signal_room_dark(cam.room.as_str())
    }

    /// The devices that are on this tick, read from the world. Devices the
    /// power network is holding inert come along in the same readout: a camera
    /// with no supply cannot trip, however the wiring is set.
    pub fn signal_readout(&self) -> Readout {
        let mut readout = Readout::default();
        let Some(net) = &self.def.signal else {
            return readout;
        };
        let s = &self.state;
        for d in &net.devices {
            let node = d.node.as_deref();
            let on = match d.kind {
                SignalKind::Door => s.doors.iter().any(|door| {
                    Some(door_node_id(door.id.clone()).as_str()) == node && door.open > 0.0
                }),
                SignalKind::Camera => (0..self.def.cameras.len()).any(|i| {
                    Some(camera_node_id(i).as_str()) == node && self.camera_sees_anyone(i)
                }),
                SignalKind::Light => d
                    .room
                    .as_deref()
                    .is_some_and(|room| s.lights_flicker <= 0.0 && !self.signal_room_dark(room)),
                SignalKind::Sensor => d.room.as_deref().is_some_and(|room| {
                    self.infiltrator_room() == Some(room)
                        || self.billy_inside().is_some_and(|(_, r)| r == room)
                }),
                SignalKind::Vacuum => s.vacuum.active,
                // A car on its way is busy; it pulses as it sets off and arrives.
                SignalKind::Lift => self.lift_for_node(node).is_some_and(|l| !s.lifts[l].idle()),
            };
            if on {
                readout.set(d.id.as_str());
            }
        }
        if let (Some(power), Some(pst)) = (&self.def.power, &self.state.power) {
            readout.unpowered = pst.inert_signals(power);
        }
        readout
    }

    /// Whether camera `i` is blind: its supply is gone, or the lights in the
    /// room it watches are out.
    ///
    /// The name is historical — callers ask "can this camera see?". It is the
    /// single camera-seam, so the power leg belongs here rather than being
    /// remembered at each call site.
    pub fn signal_blinds_camera(&self, i: usize) -> bool {
        self.def.cameras.get(i).is_some_and(|cam| {
            self.power_blinds_camera(i) || self.signal_room_dark(cam.room.as_str())
        })
    }

    /// Whether a wire is holding the door on grounded node `node` open.
    pub fn signal_door_held(&self, node: &str) -> bool {
        !self.power_device_dead(node) && self.signal_device(node).is_some_and(|(_, held)| held)
    }

    /// Whether `room`'s lights are out: switched off by the wiring, or with no
    /// supply to run at all.
    pub fn signal_room_dark(&self, room: &str) -> bool {
        self.power_room_dark(room) || self.signal_light_off(room)
    }

    /// Whether the wiring has switched `room`'s light off.
    fn signal_light_off(&self, room: &str) -> bool {
        let (Some(net), Some(st)) = (&self.def.signal, &self.state.signal) else {
            return false;
        };
        let node = light_node_id(room);
        net.devices
            .iter()
            .zip(&st.devices)
            .any(|(d, s)| d.node.as_deref() == Some(node.as_str()) && !s.on)
    }

    /// The signal device on `node`, if there is one: whether a wire drives
    /// its input, and whether that signal is on.
    fn signal_device(&self, node: &str) -> Option<(bool, bool)> {
        let (Some(net), Some(st)) = (&self.def.signal, &self.state.signal) else {
            return None;
        };
        let i = net
            .devices
            .iter()
            .position(|d| d.node.as_deref() == Some(node))?;
        Some((st.is_driven(net, i), st.devices[i].input))
    }

    /// `Command::Signal` (immediate; self-guards on paused/ended).
    pub(crate) fn signal_command(&mut self, op: SignalOp) {
        if self.paused || self.state.ended {
            return;
        }
        let Some(net) = &self.def.signal else {
            return;
        };
        let by = op.seat();
        let deny = |reason| Event::Signal {
            signal: SignalEvent::Denied { by, reason },
        };
        let cmd = match op.resolve(net) {
            Ok(cmd) => cmd,
            Err(reason) => {
                self.events.push(deny(reason));
                return;
            }
        };
        // One pair of hands: nothing is worked while electrical work or a
        // shock holds them (ADR-0016).
        if by == Seat::Infiltrator && self.state.power_busy > 0.0 {
            self.events.push(deny(SignalDenyReason::Busy));
            return;
        }
        let access = self.signal_access();
        // The price depends on how the receiving end is reached; a seat that
        // cannot reach it at all is refused by the network itself.
        let to = match &cmd {
            SignalCommand::Wire { link, .. } | SignalCommand::Cut { link, .. } => &link.to,
        };
        if let Some(via) = access.via(by, to) {
            let cost = net.tuning.cost(via);
            if cost.busy_ticks > 0 && by == Seat::Infiltrator && self.state.signal_busy > 0.0 {
                self.events.push(deny(SignalDenyReason::Busy));
                return;
            }
            if f64::from(cost.bandwidth) > self.state.bandwidth {
                self.events.push(deny(SignalDenyReason::NoBandwidth));
                return;
            }
        }
        let Some(st) = self.state.signal.as_mut() else {
            return;
        };
        let events = st.apply(net, &cmd, &access);
        for e in events {
            let cost = match &e {
                SignalEvent::Wired { cost, .. } | SignalEvent::Cut { cost, .. } => Some(*cost),
                _ => None,
            };
            if let Some(cost) = cost {
                self.state.bandwidth = (self.state.bandwidth - f64::from(cost.bandwidth)).max(0.0);
                if by == Seat::Infiltrator {
                    self.state.signal_busy += f64::from(cost.busy_ticks) * TICK_DT;
                } else {
                    self.state.stats.hacker_actions += 1;
                }
            }
            self.events.push(Event::Signal { signal: e });
        }
    }

    /// One tick of the signal network: read the world, step the network,
    /// apply what it holds to the floor. Runs right after the timers, so a
    /// held door is open before anybody moves this tick.
    pub(super) fn system_signal(&mut self) {
        self.state.signal_busy = (self.state.signal_busy - TICK_DT).max(0.0);
        if self.def.signal.is_none() || self.state.signal.is_none() {
            return;
        }
        let readout = self.signal_readout();
        let (Some(net), Some(st)) = (&self.def.signal, self.state.signal.as_mut()) else {
            return;
        };
        let events = st.step(net, &readout);

        // Doors: held open while their signal is on. Without it a door does
        // whatever its routes and badges make it do.
        for (d, ds) in net.devices.iter().zip(&st.devices) {
            if d.kind != SignalKind::Door || !ds.input || readout.unpowered.contains(&d.id) {
                continue;
            }
            if let Some(door) = self
                .state
                .doors
                .iter_mut()
                .find(|door| d.node.as_deref() == Some(door_node_id(door.id.clone()).as_str()))
            {
                door.open = door.open.max(2.0 * TICK_DT);
            }
        }

        let sent: Vec<Option<String>> = events
            .iter()
            .filter_map(|e| match e {
                SignalEvent::LiftSent { lift } => Some(
                    net.devices
                        .iter()
                        .find(|d| &d.id == lift)
                        .and_then(|d| d.node.clone()),
                ),
                _ => None,
            })
            .collect();
        for node in sent {
            if let Some(l) = self.lift_for_node(node.as_deref()) {
                self.send_lift_on(l);
            }
        }
        for e in events {
            if matches!(e, SignalEvent::VacuumRouted { .. }) {
                let routed = apply_effects(
                    &self.def,
                    &mut self.state,
                    self.cfg,
                    &[Effect::VacuumRun(VACUUM_NODE_ID.to_owned())],
                );
                self.events.extend(routed);
            }
            self.events.push(Event::Signal { signal: e });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::scenario::GhostLobbySim;
    use crate::scenario::command::{Button, Command, RunConfig, TickInput, fold};
    use crate::scenario::event::Event;
    use crate::scenario::ghost_lobby::ghost_lobby;
    use crate::scenario::signal::Via;
    use crate::scenario::signal::ghost_lobby_wiring::ghost_lobby_wired;
    use crate::scenario::signal::sim::{Seat, SignalEvent, SignalIndex, SignalOp};

    fn wired() -> GhostLobbySim {
        GhostLobbySim::new(ghost_lobby_wired(), RunConfig::standard(), 123456).expect("valid")
    }

    fn index(sim: &GhostLobbySim, id: &str) -> SignalIndex {
        let net = sim.definition().signal.as_ref().expect("wired");
        SignalIndex(
            net.devices
                .iter()
                .position(|d| d.id.as_str() == id)
                .expect("device") as u16,
        )
    }

    fn step(sim: &mut GhostLobbySim, cmds: &[Command]) -> Vec<Event> {
        let mut held = Default::default();
        let input: TickInput = fold(cmds, &mut held);
        sim.tick(&input)
    }

    fn signal_events(events: &[Event]) -> Vec<&SignalEvent> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Signal { signal } => Some(signal),
                _ => None,
            })
            .collect()
    }

    fn wire(sim: &GhostLobbySim, by: Seat, from: &str, to: &str) -> Command {
        Command::Signal {
            op: SignalOp::Wire {
                by,
                from: index(sim, from),
                to: index(sim, to),
            },
        }
    }

    #[test]
    fn an_unwired_floor_offers_no_access_and_no_readout() {
        let sim = GhostLobbySim::new(ghost_lobby(), RunConfig::standard(), 1).expect("valid");
        assert!(sim.signal_access().infiltrator.is_empty());
        assert!(sim.signal_readout().on.is_empty());
        assert!(sim.state().signal.is_none());
    }

    #[test]
    fn the_infiltrator_reaches_the_kitchen_and_the_hacker_waits_on_a_pivot() {
        let sim = wired();
        let access = sim.signal_access();
        assert!(access.infiltrator.contains_key(&"light-kitchen".into()));
        assert!(!access.infiltrator.contains_key(&"light-office".into()));
        // From the van the floor waits on a pivot.
        assert!(
            !access.hacker.contains_key(&"door-d1".into()),
            "{:?}",
            access.hacker
        );
    }

    #[test]
    fn a_signal_holds_a_door_open_and_its_impulse_passes_on() {
        let mut sim = wired();
        step(
            &mut sim,
            &[Command::Pivot {
                target: crate::scenario::command::PivotTarget::Bridge,
            }],
        );
        assert!(sim.signal_access().hacker.contains_key(&"door-d1".into()));
        let bandwidth = sim.state().bandwidth;
        let cmd = wire(&sim, Seat::Hacker, "vac-0", "door-d1");
        let events = step(&mut sim, &[cmd]);
        assert!(
            sim.state().bandwidth < bandwidth - 5.0,
            "remote work costs bandwidth"
        );
        assert_eq!(sim.state().signal_busy, 0.0);
        assert!(
            signal_events(&events)
                .iter()
                .any(|e| matches!(e, SignalEvent::Wired { .. })),
            "{events:?}"
        );
        assert_eq!(sim.state().doors[0].open, 0.0, "nothing drives it yet");

        // The vacuum setting off fires one impulse down the wire: the door is
        // held for that tick and then left to close on its own.
        sim.state.vacuum.active = true;
        let events = step(&mut sim, &[]);
        assert!(
            signal_events(&events).iter().any(|e| matches!(
                e,
                SignalEvent::Driven { device, on: true } if device.as_str() == "door-d1"
            )),
            "{events:?}"
        );
        assert!(sim.state().doors[0].open > 0.0, "held open");
        let events = step(&mut sim, &[]);
        assert!(
            signal_events(&events).iter().any(|e| matches!(
                e,
                SignalEvent::Driven { device, on: false } if device.as_str() == "door-d1"
            )),
            "{events:?}"
        );
    }

    #[test]
    fn a_wire_switches_a_room_dark_and_a_dark_room_blinds_its_camera() {
        let mut sim = wired();
        // The infiltrator stands in the kitchen: wire the vacuum into the
        // hall lights, then set the vacuum off. Its start flips the hall dark.
        let cmd = wire(&sim, Seat::Infiltrator, "vac-0", "light-kitchen");
        step(&mut sim, &[cmd]);
        assert!(
            !sim.signal_room_dark("kitchen"),
            "wiring alone changes nothing"
        );
        sim.state.vacuum.active = true;
        let events = step(&mut sim, &[]);
        assert!(
            signal_events(&events).iter().any(|e| matches!(
                e,
                SignalEvent::Switched { device, on: false } if device.as_str() == "light-kitchen"
            )),
            "{events:?}"
        );
        assert!(sim.signal_room_dark("kitchen"));
        assert!(!sim.signal_room_dark("hall"));
        // It stays dark while the vacuum runs: a toggle, not a hold.
        step(&mut sim, &[]);
        step(&mut sim, &[]);
        assert!(sim.signal_room_dark("kitchen"));
    }

    #[test]
    fn hidden_sensors_are_worked_only_over_the_network() {
        let mut sim = GhostLobbySim::new(
            crate::scenario::rooftop::ghost_lobby_rooftop(),
            RunConfig::standard(),
            123456,
        )
        .expect("valid");
        // Put the infiltrator in the hall, at the sensor's room.
        let hall = sim
            .definition()
            .rooms
            .iter()
            .find(|r| r.id.as_str() == "hall")
            .expect("hall")
            .clone();
        sim.state.player.place = crate::scenario::state::Place::Floor;
        sim.state.player.y = sim.definition().world.floor - sim.definition().player.h;
        sim.state.player.x = hall.x + hall.w * 0.5;
        let access = sim.signal_access();
        assert_eq!(
            access.via(Seat::Infiltrator, &"light-hall".into()),
            Some(Via::Hand)
        );
        assert_eq!(access.via(Seat::Infiltrator, &"sensor-hall".into()), None);
        // The hacker reaches it remotely once on the bridge.
        step(
            &mut sim,
            &[Command::Pivot {
                target: crate::scenario::command::PivotTarget::Bridge,
            }],
        );
        assert_eq!(
            sim.signal_access().via(Seat::Hacker, &"sensor-hall".into()),
            Some(Via::Remote),
            "{:?}",
            sim.signal_access().hacker
        );
    }

    #[test]
    fn wiring_by_hand_keeps_the_infiltrator_busy_and_costs_no_bandwidth() {
        let mut sim = wired();
        assert_eq!(
            sim.signal_access()
                .via(Seat::Infiltrator, &"light-kitchen".into()),
            Some(Via::Hand)
        );
        let bandwidth = sim.state().bandwidth;
        let cmd = wire(&sim, Seat::Infiltrator, "cam-0", "light-kitchen");
        step(&mut sim, &[cmd]);
        assert!(sim.state().signal_busy > 1.0);
        assert!(sim.state().bandwidth >= bandwidth, "no bandwidth by hand");
        // Busy hands don't walk.
        let x = sim.state().player.x;
        step(
            &mut sim,
            &[Command::SetButton {
                button: Button::Right,
                down: true,
            }],
        );
        assert_eq!(sim.state().player.x, x);
    }

    fn rooftop() -> GhostLobbySim {
        GhostLobbySim::new(
            crate::scenario::rooftop::ghost_lobby_rooftop(),
            RunConfig::standard(),
            7,
        )
        .expect("valid")
    }

    #[test]
    fn the_front_door_flips_the_dark_kitchen_on_and_off_again() {
        let mut s = rooftop();
        s.tick(&TickInput::default());
        assert!(s.signal_room_dark("kitchen"), "the kitchen starts dark");
        assert!(!s.signal_room_dark("office"));
        let d0 = s
            .state()
            .doors
            .iter()
            .position(|d| d.id.as_str() == crate::scenario::rooftop::FRONT_DOOR)
            .expect("front door");
        // Open it for half a second: the kitchen lights come on.
        s.state.doors[d0].open = 0.5;
        for _ in 0..3 {
            s.tick(&TickInput::default());
        }
        assert!(!s.signal_room_dark("kitchen"), "lit while the door is open");
        // Once it has shut, they go off again.
        for _ in 0..60 {
            s.tick(&TickInput::default());
        }
        assert_eq!(s.state().doors[d0].open, 0.0);
        assert!(s.signal_room_dark("kitchen"), "dark once it shuts");
    }

    #[test]
    fn the_service_door_opens_for_anyone_in_the_exit_room() {
        let mut s = rooftop();
        let exit = s
            .definition()
            .rooms
            .iter()
            .find(|r| r.id.as_str() == "exit")
            .expect("exit room")
            .clone();
        let d4 = s
            .state()
            .doors
            .iter()
            .position(|d| d.id.as_str() == "D4")
            .expect("service door");
        s.tick(&TickInput::default());
        assert_eq!(s.state().doors[d4].open, 0.0);
        s.state.player.place = crate::scenario::state::Place::Floor;
        s.state.player.y = s.definition().world.floor - s.definition().player.h;
        s.state.player.x = exit.x + exit.w * 0.5;
        // Sensor, then one wire: a couple of ticks.
        for _ in 0..3 {
            s.tick(&TickInput::default());
        }
        assert!(s.state().doors[d4].open > 0.0, "held open");
        assert!(s.signal_door_held("door-d4"));
    }
}
