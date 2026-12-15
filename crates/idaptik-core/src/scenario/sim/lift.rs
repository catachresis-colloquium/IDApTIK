//! Lifts: a car per shaft, a stop per storey.
//!
//! A storey is a stretch of the world line (see
//! [`crate::scenario::definition::StoreyDef`]), so a lift is the one way a body
//! gets from one stretch to another: it steps in at a stop, the car travels,
//! and it steps out at another stop's x. While inside, the body is carried
//! (`Place::Lift`, or `BillyState::riding`) and nothing sees it, nor it them.
//!
//! The car answers one call at a time: pressed while it stands elsewhere, it
//! comes; pressed while it stands here, the presser boards and it leaves for
//! the next stop up the shaft (wrapping to the bottom). Billy rides it straight
//! to the stop on his target's storey.

use super::GhostLobbySim;
use crate::scenario::common::{BillyMode, Phase};
use crate::scenario::constants as c;
use crate::scenario::event::{Event, LiftRider};
use crate::scenario::mathf::TICK_DT;
use crate::scenario::state::{LiftTrip, Place};

/// How close a body's centre must be to a stop to use it.
pub const LIFT_REACH: f64 = 24.0;

impl GhostLobbySim {
    /// The lift stop in reach of centre `cx`, on its storey: `(lift, stop)`.
    pub fn lift_stop_near(&self, cx: f64) -> Option<(usize, usize)> {
        let storey = self.def.storey_at(cx)?;
        self.def.lifts.iter().enumerate().find_map(|(l, lift)| {
            lift.stops
                .iter()
                .position(|s| {
                    self.def.storey(&s.storey) == Some(storey) && (s.x - cx).abs() <= LIFT_REACH
                })
                .map(|k| (l, k))
        })
    }

    /// The stop lift `l` makes on storey `storey`.
    fn lift_stop_on(&self, l: usize, storey: usize) -> Option<usize> {
        self.def
            .lifts
            .get(l)?
            .stops
            .iter()
            .position(|s| self.def.storey(&s.storey) == Some(storey))
    }

    /// A lift with stops on both storeys, and its stop on each.
    fn lift_between(&self, from: usize, to: usize) -> Option<(usize, usize, usize)> {
        (0..self.def.lifts.len())
            .find_map(|l| Some((l, self.lift_stop_on(l, from)?, self.lift_stop_on(l, to)?)))
    }

    /// Whether lift `l`'s controller node has power (issue #289). The
    /// controller is a grounded-network node (`lift-<id>`); a node in
    /// `dead_nodes` is without supply, so the car cannot be sent.
    ///
    /// Decision (recorded for #289's open point): the power rule applies
    /// to every sender, Billy included -- a dead lift strands Billy's
    /// route exactly as it strands the infiltrator's, because the rule is
    /// about the car, not the caller. A car already under way when power
    /// dies finishes its trip and lets its rider out: `system_lifts`
    /// does not consult this gate.
    pub fn lift_powered(&self, l: usize) -> bool {
        let Some(def) = self.def.lifts.get(l) else {
            return false;
        };
        !self
            .state
            .dead_nodes
            .contains(&crate::scenario::floor_graph::lift_node_id(&def.id))
    }

    /// The use-key prompt at the lift stop in reach of the infiltrator,
    /// for frontends to show (issue #289). `None` away from any stop or
    /// while riding.
    pub fn lift_hint(&self) -> Option<&'static str> {
        if self.state.player.place != Place::Floor {
            return None;
        }
        let cx = self.state.player.x + self.def.player.w / 2.0;
        let (l, k) = self.lift_stop_near(cx)?;
        if !self.lift_powered(l) {
            return Some("Lift: no power");
        }
        let car = &self.state.lifts[l];
        if !car.idle() {
            Some("Lift: on its way")
        } else if car.at == k {
            Some("E: ride the lift")
        } else {
            Some("E: call the lift")
        }
    }

    /// The arrival chime draws Billy (issue #289), as the vacuum's noise
    /// does: in a crisis, on the arrival storey, within `distract_dist`,
    /// with no belief formed, he records the stop as the last known
    /// position and investigates unless already pursuing, securing,
    /// guarding or calling the boss. `rider_was_billy` is captured
    /// before the arrival code clears `riding`, so Billy is never drawn
    /// by a car he himself rode in.
    fn lift_chime(&mut self, stop_x: f64, rider_was_billy: bool) {
        if rider_was_billy
            || self.state.billy.riding.is_some()
            || self.state.billy.mode == BillyMode::Offsite
            || self.state.phase != Phase::Crisis
            || self.state.billy.belief.is_some()
        {
            return;
        }
        let billy_cx = self.state.billy.x + self.def.billy.w / 2.0;
        if !self.same_storey(billy_cx, stop_x)
            || crate::scenario::mathf::dist(self.state.billy.x, stop_x)
                >= self.actor.stats.distract_dist
        {
            return;
        }
        self.state.billy.last_known_x = stop_x;
        if !matches!(
            self.state.billy.mode,
            BillyMode::Pursue | BillyMode::Secure | BillyMode::Guard | BillyMode::CallBoss
        ) {
            self.set_billy_mode(BillyMode::Investigate);
        }
    }

    /// Send lift `l`'s car to stop `to`, if it is standing elsewhere.
    /// Returns whether it left. An unpowered lift goes nowhere, whoever
    /// asks (wire, hack, infiltrator or Billy).
    pub(crate) fn send_lift(&mut self, l: usize, to: usize, rider: Option<LiftRider>) -> bool {
        let Some(def) = self.def.lifts.get(l) else {
            return false;
        };
        let Some(car) = self.state.lifts.get(l) else {
            return false;
        };
        if !car.idle() || car.at == to || to >= def.stops.len() || !self.lift_powered(l) {
            return false;
        }
        let level = |k: usize| {
            self.def
                .storey(&def.stops[k].storey)
                .map(|i| self.def.storeys[i].level)
                .unwrap_or(0)
        };
        let storeys = (level(to) - level(car.at)).unsigned_abs().max(1);
        let left = def.travel_time * f64::from(storeys);
        let lift = def.id.clone();
        self.state.lifts[l].trip = Some(LiftTrip { to, left });
        self.events.push(Event::LiftDeparted { lift, to, rider });
        true
    }

    /// The lift whose controller is grounded-network node `node`.
    pub(crate) fn lift_for_node(&self, node: Option<&str>) -> Option<usize> {
        let node = node?;
        self.def
            .lifts
            .iter()
            .position(|l| crate::scenario::floor_graph::lift_node_id(&l.id) == node)
    }

    /// Send lift `l`'s car on to its next stop, empty (a wire or the hacker
    /// did it, not a passenger).
    pub(crate) fn send_lift_on(&mut self, l: usize) -> bool {
        let Some(car) = self.state.lifts.get(l) else {
            return false;
        };
        let to = self.next_stop(l, car.at);
        self.send_lift(l, to, None)
    }

    /// The next stop up the shaft from `k`, wrapping to the bottom.
    fn next_stop(&self, l: usize, k: usize) -> usize {
        let n = self.def.lifts[l].stops.len().max(1);
        (k + 1) % n
    }

    /// Move the cars; let out whoever reaches their stop.
    pub(super) fn system_lifts(&mut self) {
        for l in 0..self.state.lifts.len() {
            let Some(mut trip) = self.state.lifts[l].trip else {
                continue;
            };
            trip.left -= TICK_DT;
            if trip.left > 0.0 {
                self.state.lifts[l].trip = Some(trip);
                continue;
            }
            self.state.lifts[l] = crate::scenario::state::LiftState {
                at: trip.to,
                trip: None,
            };
            let stop_x = self.def.lifts[l].stops[trip.to].x;
            // Captured before `riding` is cleared below: the chime must
            // not draw Billy to a car he rode in himself (#289).
            let rider_was_billy = self.state.billy.riding == Some(l);
            if self.state.player.place == (Place::Lift { lift: l }) {
                let p = &mut self.state.player;
                p.place = Place::Floor;
                p.x = stop_x - self.def.player.w / 2.0;
                p.vx = 0.0;
                p.vy = 0.0;
                p.grounded = true;
                // The doors open with a chime: anyone near hears it.
                p.noise = p.noise.max(c::NOISE_LAND);
            }
            if self.state.billy.riding == Some(l) {
                self.state.billy.riding = None;
                self.state.billy.x = stop_x - self.def.billy.w / 2.0;
                self.state.billy.vx = 0.0;
            }
            self.events.push(Event::LiftArrived {
                lift: self.def.lifts[l].id.clone(),
                stop: trip.to,
            });
            self.lift_chime(stop_x, rider_was_billy);
        }
    }

    /// The infiltrator at a lift stop: interact calls the car, or boards it
    /// when it is standing here. Returns whether a stop was in reach (it then
    /// owns the interact key this tick).
    pub(super) fn lift_interaction(&mut self, pressed: bool) -> bool {
        if self.state.player.place != Place::Floor {
            return false;
        }
        let cx = self.state.player.x + self.def.player.w / 2.0;
        let Some((l, k)) = self.lift_stop_near(cx) else {
            return false;
        };
        if !pressed {
            return true;
        }
        let car = &self.state.lifts[l];
        if !car.idle() {
            return true;
        }
        if car.at == k {
            let to = self.next_stop(l, k);
            if self.send_lift(l, to, Some(LiftRider::Infiltrator)) {
                let p = &mut self.state.player;
                p.place = Place::Lift { lift: l };
                p.vx = 0.0;
                p.hidden = false;
                p.crouching = false;
                p.sprinting = false;
            }
        } else if self.send_lift(l, k, None) {
            // `send_lift` logged the departure; the call is what the player did.
            self.events.push(Event::LiftCalled {
                lift: self.def.lifts[l].id.clone(),
                stop: k,
            });
        }
        true
    }

    /// Billy wants `target_x` on another storey: walk him to the lift, call
    /// it, ride it. Returns the x to walk towards instead, or `None` when he is
    /// standing at the stop dealing with the lift (he does not walk this tick).
    pub(super) fn billy_lift_route(&mut self, target_x: f64) -> Option<f64> {
        if self.def.lifts.is_empty() {
            return Some(target_x);
        }
        let w = self.def.billy.w;
        let centre = self.state.billy.x + w / 2.0;
        let (Some(here), Some(there)) = (
            self.def.storey_at(centre),
            self.def.storey_at(target_x + w / 2.0),
        ) else {
            return Some(target_x);
        };
        if here == there {
            return Some(target_x);
        }
        let Some((l, from, to)) = self.lift_between(here, there) else {
            return Some(target_x);
        };
        let stop_x = self.def.lifts[l].stops[from].x;
        if (stop_x - centre).abs() > LIFT_REACH * 0.5 {
            return Some(stop_x - w / 2.0);
        }
        let car = &self.state.lifts[l];
        if car.idle() {
            if car.at == from {
                if self.send_lift(l, to, Some(LiftRider::Billy)) {
                    self.state.billy.riding = Some(l);
                }
            } else if self.send_lift(l, from, None) {
                self.events.push(Event::LiftCalled {
                    lift: self.def.lifts[l].id.clone(),
                    stop: from,
                });
            }
        }
        self.state.billy.vx = 0.0;
        None
    }
}

// --- storey geometry ---------------------------------------------------------
//
// The canonical floor's clamps and lines are constants measured on its one
// storey, `[20, 1260)`. On a floor with storeys the same offsets are taken
// from the ends of the storey the body stands on, so each storey behaves like
// the canonical floor at its own width; on a floor without, the constants are
// returned untouched, so its numbers (and every golden) are exactly as before.

/// The canonical floor's ends, the offsets below are measured from.
const CANON: (f64, f64) = (20.0, c::WORLD_WIDTH);

impl GhostLobbySim {
    /// `(lo, hi)` offset from the ends of the storey under `x`, as `canon` sits
    /// inside the canonical floor.
    fn storey_clamp(&self, x: f64, canon: (f64, f64)) -> (f64, f64) {
        if self.def.storeys.is_empty() {
            return canon;
        }
        let (lo, hi) = self.def.storey_span_at(x);
        (lo + (canon.0 - CANON.0), hi - (CANON.1 - canon.1))
    }

    /// Whether `a` and `b` are on one storey: always, on a floor without
    /// storeys. Distance rules that are not gated by a shared room (hearing,
    /// the vacuum's pull, a pickpocket) use it, so a storey's end is as deaf
    /// as it is solid however close the next storey's stretch starts.
    pub(crate) fn same_storey(&self, a: f64, b: f64) -> bool {
        self.def.storeys.is_empty() || self.def.storey_at(a) == self.def.storey_at(b)
    }

    /// Where the infiltrator's left edge may go, standing at `x`.
    pub(crate) fn player_clamp(&self, x: f64) -> (f64, f64) {
        let centre = x + self.def.player.w / 2.0;
        self.storey_clamp(centre, (c::PLAYER_CLAMP_LO, c::PLAYER_CLAMP_HI))
    }

    /// Where Billy's left edge may go, standing at `x`.
    pub(crate) fn billy_clamp(&self, x: f64) -> (f64, f64) {
        let centre = x + self.def.billy.w / 2.0;
        self.storey_clamp(centre, (c::BILLY_CLAMP_LO, c::BILLY_CLAMP_HI))
    }

    /// Where a thrown USB can come to rest.
    pub(crate) fn usb_clamp(&self) -> (f64, f64) {
        self.storey_clamp(self.state.usb.x, (c::USB_CLAMP_LO, c::USB_CLAMP_HI))
    }

    /// Where a rescue may push the infiltrator to.
    pub(crate) fn rescue_clamp(&self) -> (f64, f64) {
        let centre = self.state.player.x + self.def.player.w / 2.0;
        self.storey_clamp(centre, (28.0, 1230.0))
    }

    /// The service exit's prompt line and extraction line (the body's left
    /// edge): measured back from the exit room's far wall.
    pub(crate) fn objective_room(
        &self,
        kind: crate::scenario::definition::ObjectiveKind,
        fallback: &'static str,
    ) -> Option<&str> {
        self.def
            .objectives
            .iter()
            .find(|o| o.kind == kind)
            .and_then(|o| o.room.as_ref().map(|r| r.as_str()))
            .or(Some(fallback))
    }

    pub(crate) fn exit_line(&self) -> (f64, f64) {
        let canon = (c::EXIT_PROMPT_X, c::EXIT_X);
        if self.def.storeys.is_empty() {
            return canon;
        }
        match self.def.rooms.iter().find(|r| {
            Some(r.id.as_str())
                == self.objective_room(crate::scenario::definition::ObjectiveKind::Exit, "exit")
        }) {
            Some(r) => (
                r.right() - (CANON.1 - canon.0),
                r.right() - (CANON.1 - canon.1),
            ),
            None => canon,
        }
    }

    /// Past this x the vacuum is in the laundry, out of the van's reach.
    pub(crate) fn vacuum_lag_x(&self) -> f64 {
        if self.def.storeys.is_empty() {
            return c::VAC_LAG_X;
        }
        self.def
            .rooms
            .iter()
            .find(|r| r.id.as_str() == "laundry")
            .map_or(c::VAC_LAG_X, |r| r.x)
    }
}

/// Whether a snapshot's lift state fits `def`: one car per lift, every car
/// at (or bound for) a stop its lift has, every rider in a car that exists.
/// `restore` refuses a snapshot that does not, rather than panic on an index
/// at the first tick or the first `E` at a stop.
pub(super) fn lift_state_fits(
    def: &crate::scenario::definition::ScenarioDefinition,
    state: &crate::scenario::state::RuntimeState,
) -> Result<(), Vec<crate::scenario::definition::ValidationError>> {
    let bad = |field: &str| {
        Err(vec![
            crate::scenario::definition::ValidationError::SnapshotStateMismatch {
                field: field.to_owned(),
            },
        ])
    };
    if state.lifts.len() != def.lifts.len() {
        return bad("lifts");
    }
    for (car, lift) in state.lifts.iter().zip(&def.lifts) {
        let stops = lift.stops.len();
        if car.at >= stops || car.trip.is_some_and(|t| t.to >= stops) {
            return bad("lifts.stop");
        }
    }
    if let Place::Lift { lift } = state.player.place
        && lift >= def.lifts.len()
    {
        return bad("player.place");
    }
    if state.billy.riding.is_some_and(|l| l >= def.lifts.len()) {
        return bad("billy.riding");
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::scenario::command::{Button, Command, RunConfig, TickInput, fold};
    use crate::scenario::definition::{LiftDef, LiftStopDef, ScenarioDefinition, StoreyDef};
    use crate::scenario::ghost_lobby::ghost_lobby;
    use crate::scenario::signal::ghost_lobby_wiring::floor_wiring;

    /// How far up the world line the upper storey's stretch is moved.
    const UP: f64 = 1205.0;

    /// The canonical floor split over two storeys: kitchen, hall and office on
    /// the ground; laundry and exit upstairs, reached by a lift from the
    /// office's far end into the laundry.
    pub(crate) fn two_storey() -> ScenarioDefinition {
        two_storey_up(UP)
    }

    /// [`two_storey`] with the upper storey's stretch moved along the
    /// world line by `up_by` (`0.0`: the storeys' stretches touch, which
    /// validates).
    pub(crate) fn two_storey_up(up_by: f64) -> ScenarioDefinition {
        let mut def = ghost_lobby();
        let upstairs = |id: &str| matches!(id, "laundry" | "exit");
        for r in &mut def.rooms {
            if upstairs(r.id.as_str()) {
                r.x += up_by;
            }
        }
        // D3 stood between the office and the laundry: that wall is now two
        // storeys' ends, and the lift is the way through.
        def.doors.retain(|d| d.id.as_str() != "D3");
        for d in &mut def.doors {
            if d.x > 795.0 {
                d.x += up_by;
            }
        }
        for h in &mut def.hide_spots {
            if upstairs(h.room.as_str()) {
                h.x += up_by;
            }
        }
        for cam in &mut def.cameras {
            if upstairs(cam.room.as_str()) {
                cam.x += up_by;
                cam.range = (cam.range.0 + up_by, cam.range.1 + up_by);
            }
        }
        def.props.chute.x += up_by;
        def.storeys = vec![
            StoreyDef {
                id: "ground".into(),
                name: "Ground".into(),
                level: 0,
                span: (20.0, 795.0),
            },
            StoreyDef {
                id: "first".into(),
                name: "First".into(),
                level: 1,
                span: (795.0 + up_by, 1260.0 + up_by),
            },
        ];
        def.lifts = vec![LiftDef {
            id: "main".into(),
            label: "Lift".into(),
            stops: vec![
                LiftStopDef {
                    storey: "ground".into(),
                    x: 760.0,
                },
                LiftStopDef {
                    storey: "first".into(),
                    x: 830.0 + up_by,
                },
            ],
            travel_time: 3.0,
            start: 0,
        }];
        def.signal = Some(floor_wiring(&def));
        def
    }

    fn sim() -> GhostLobbySim {
        GhostLobbySim::new(two_storey(), RunConfig::standard(), 123456).expect("valid")
    }

    fn step(sim: &mut GhostLobbySim, cmds: &[Command], held: &mut crate::scenario::Buttons) {
        let _ = sim.tick(&fold(cmds, held));
    }

    fn idle(sim: &mut GhostLobbySim, ticks: u32) {
        for _ in 0..ticks {
            let _ = sim.tick(&TickInput::default());
        }
    }

    fn centre(sim: &GhostLobbySim) -> f64 {
        sim.state.player.x + sim.def.player.w / 2.0
    }

    fn stand_at(sim: &mut GhostLobbySim, cx: f64) {
        sim.state.player.x = cx - sim.def.player.w / 2.0;
    }

    fn press(sim: &mut GhostLobbySim) {
        let mut held = Default::default();
        step(
            sim,
            &[
                Command::SetButton {
                    button: Button::Interact,
                    down: true,
                },
                Command::Interact,
            ],
            &mut held,
        );
        step(
            sim,
            &[Command::SetButton {
                button: Button::Interact,
                down: false,
            }],
            &mut held,
        );
    }

    #[test]
    fn the_two_storey_building_validates() {
        let def = two_storey();
        assert_eq!(def.ok(), Ok(()));
        assert_eq!(def.storey_at(100.0), Some(0));
        assert_eq!(def.storey_at(2100.0), Some(1));
        assert_eq!(def.storey_at(1500.0), None, "between storeys is nowhere");
    }

    #[test]
    fn a_storey_out_of_line_is_refused() {
        let mut def = two_storey();
        def.storeys[1].span.0 = 700.0;
        assert!(def.ok().unwrap_err().iter().any(|e| matches!(
            e,
            crate::scenario::definition::ValidationError::StoreysOverlap { .. }
        )));
        let mut def = two_storey();
        def.lifts[0].stops[1].storey = "ground".into();
        assert!(def.ok().unwrap_err().iter().any(|e| matches!(
            e,
            crate::scenario::definition::ValidationError::LiftMalformed { .. }
        )));
    }

    #[test]
    fn ride_up_and_step_out_on_the_first_floor() {
        let mut s = sim();
        stand_at(&mut s, 760.0);
        press(&mut s);
        assert_eq!(s.state.player.place, Place::Lift { lift: 0 }, "boarded");
        idle(&mut s, 60 * 3 + 2);
        assert_eq!(s.state.player.place, Place::Floor, "stepped out");
        assert!((centre(&s) - (830.0 + UP)).abs() < 1.0, "at the upper stop");
        assert_eq!(s.def.storey_at(centre(&s)), Some(1));
        assert_eq!(
            GhostLobbySim::room_id_at(&s.def, s.state.player.x),
            Some("laundry")
        );
        // Walking on stays on the first floor: the storey's end stops the body.
        let mut held = Default::default();
        for _ in 0..240 {
            step(
                &mut s,
                &[Command::SetButton {
                    button: Button::Left,
                    down: true,
                }],
                &mut held,
            );
        }
        assert!(s.state.player.x >= 795.0 + UP, "the stairwell wall holds");
    }

    #[test]
    fn a_car_upstairs_is_called_down_first() {
        let mut s = sim();
        s.state.lifts[0].at = 1;
        stand_at(&mut s, 760.0);
        press(&mut s);
        assert_eq!(s.state.player.place, Place::Floor, "nothing to board yet");
        assert_eq!(s.state.lifts[0].trip.map(|t| t.to), Some(0), "called down");
        idle(&mut s, 60 * 3 + 2);
        assert!(s.state.lifts[0].idle());
        assert_eq!(s.state.lifts[0].at, 0);
        press(&mut s);
        assert_eq!(s.state.player.place, Place::Lift { lift: 0 });
    }

    #[test]
    fn nothing_sees_inside_the_car() {
        let mut s = sim();
        stand_at(&mut s, 760.0);
        press(&mut s);
        assert!(!s.infiltrator_outside(), "a lift is inside the building");
        assert!((0..s.def.cameras.len()).all(|i| !s.camera_sees_player(i)));
    }

    #[test]
    fn billy_takes_the_lift_to_reach_the_first_floor() {
        let mut s = sim();
        s.state.billy.x = 300.0;
        let target = 2100.0;
        let mut rode = false;
        for _ in 0..60 * 30 {
            s.move_billy_toward(target, 120.0);
            s.system_lifts();
            rode |= s.state.billy.riding.is_some();
            if s.def.storey_at(s.state.billy.x + s.def.billy.w / 2.0) == Some(1) {
                break;
            }
        }
        assert!(rode, "he rode the lift");
        assert_eq!(
            s.def.storey_at(s.state.billy.x + s.def.billy.w / 2.0),
            Some(1),
            "he got upstairs"
        );
        for _ in 0..60 * 10 {
            s.move_billy_toward(target, 120.0);
        }
        assert!(
            (s.state.billy.x - target).abs() < 4.0,
            "and walked on to it"
        );
    }

    #[test]
    fn a_wire_sends_the_car_and_it_pulses_on_the_way() {
        use crate::scenario::signal::SignalKind;
        let s = sim();
        let net = s.def.signal.as_ref().expect("wired");
        let lift = net
            .devices
            .iter()
            .find(|d| d.kind == SignalKind::Lift)
            .expect("the lift is a signal device")
            .clone();
        assert_eq!(lift.room.as_deref(), Some("office"));
        assert!(
            s.graph.node(lift.node.as_deref().unwrap()).is_some(),
            "and a node on the network"
        );
        let mut s = s;
        assert!(s.send_lift_on(0));
        let readout = s.signal_readout();
        assert!(readout.is_on(&lift.id), "busy while under way");
    }

    #[test]
    fn the_hacker_sends_the_car_over_the_network() {
        use crate::scenario::command::PivotTarget;
        use crate::scenario::sim::NetNodeIndex;
        let mut s = sim();
        let _ = s.drain_events();
        s.pivot(PivotTarget::Bridge);
        let node = s
            .graph
            .nodes
            .iter()
            .position(|n| n.id == crate::scenario::floor_graph::lift_node_id("main"))
            .expect("the lift is on the network");
        let _ = s.drain_events();
        s.net_hack(NetNodeIndex(node as u32));
        let events = s.drain_events();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::LiftDeparted { rider: None, .. })),
            "the hack sends the car on, empty: {events:?}"
        );
        assert!(s.state.lifts[0].trip.is_some());
    }

    // --- review 2026-11-20 (manager-run, idaptik2) -------------------------

    /// Billy in the car that just left the ground stop, carrying the note.
    fn billy_riding_up_with_the_note(s: &mut GhostLobbySim) {
        s.state.lifts[0].trip = Some(LiftTrip { to: 1, left: 3.0 });
        s.state.billy.riding = Some(0);
        s.state.billy.x = 760.0 - s.def.billy.w / 2.0;
        s.state.note.billy_has = true;
        s.state.billy.has_note = true;
    }

    #[test]
    fn nobody_pickpockets_billy_through_the_lift_doors() {
        let mut s = sim();
        billy_riding_up_with_the_note(&mut s);
        // Just out of the stop's reach (so the lift does not own the key),
        // well inside the pickpocket distance of where Billy boarded.
        stand_at(&mut s, 760.0 - LIFT_REACH - 10.0);
        s.state.usb.x = 560.0; // out of reach, so the USB does not own the key
        s.state.lights_flicker = 5.0;
        let mut held = Default::default();
        step(
            &mut s,
            &[Command::SetButton {
                button: Button::Interact,
                down: true,
            }],
            &mut held,
        );
        for _ in 0..60 {
            step(&mut s, &[], &mut held);
        }
        assert!(s.state.billy.riding.is_some(), "still under way");
        assert!(
            !s.state.player.has_note && s.state.note.billy_has,
            "the note was lifted off Billy inside a moving car"
        );
    }

    #[test]
    fn billy_does_not_grab_through_the_lift_doors() {
        use crate::scenario::common::{BillyMode, ObjectKind, Phase};
        let mut s = sim();
        billy_riding_up_with_the_note(&mut s);
        s.state.note.billy_has = false;
        s.state.billy.has_note = false;
        s.state.phase = Phase::Crisis;
        s.state.billy.mode = BillyMode::Secure;
        s.state.billy.target = Some(ObjectKind::Usb);
        s.state.usb.x = 760.0; // lying at the landing doors he left from
        stand_at(&mut s, 100.0);
        idle(&mut s, 1);
        assert!(s.state.billy.riding.is_some(), "still under way");
        assert!(
            !s.state.usb.billy_has,
            "Billy took the USB from inside a moving car"
        );
    }

    /// The storeys' stretches touch: the ground's office ends where the
    /// first floor's laundry begins. The definition validates.
    fn touching() -> GhostLobbySim {
        let def = two_storey_up(0.0);
        assert_eq!(def.ok(), Ok(()));
        GhostLobbySim::new(def, RunConfig::standard(), 123456).expect("valid")
    }

    #[test]
    fn billy_does_not_hear_through_the_floor() {
        use crate::scenario::common::{BillyMode, Phase};
        let mut s = touching();
        s.state.phase = Phase::Crisis;
        s.state.billy.mode = BillyMode::Assess;
        s.state.billy.x = 640.0; // ground floor, office
        stand_at(&mut s, 880.0); // first floor, laundry: 240 away on the line
        assert_ne!(
            s.def.storey_at(centre(&s)),
            s.def.storey_at(s.state.billy.x + s.def.billy.w / 2.0)
        );
        s.state.player.noise = 1.0;
        idle(&mut s, 1);
        assert_ne!(
            s.state.billy.mode,
            BillyMode::Investigate,
            "Billy heard the infiltrator on another storey (last_known_x={})",
            s.state.billy.last_known_x
        );
    }

    #[test]
    fn the_vacuum_upstairs_does_not_distract_billy_downstairs() {
        use crate::scenario::common::{BillyMode, Phase};
        let mut s = touching();
        s.state.phase = Phase::Crisis;
        s.state.billy.mode = BillyMode::Assess;
        s.state.billy.x = 640.0; // ground floor, office
        s.state.vacuum.active = true;
        s.state.vacuum.x = 860.0; // first floor, laundry, short of the chute
        stand_at(&mut s, 100.0);
        idle(&mut s, 1);
        assert_ne!(
            s.state.billy.mode,
            BillyMode::Investigate,
            "a vacuum on another storey drew Billy (last_known_x={})",
            s.state.billy.last_known_x
        );
    }

    #[test]
    fn a_snapshot_with_a_car_bound_for_a_stop_the_lift_lacks_is_refused() {
        let mut s = sim();
        idle(&mut s, 5);
        let mut snap = s.snapshot();
        snap.state.lifts[0].trip = Some(LiftTrip { to: 7, left: 0.01 });
        match GhostLobbySim::restore(snap.definition.clone(), snap) {
            // Before the fix: restored, then the first tick panicked here
            // (index out of bounds: the lift has 2 stops, the trip names 7).
            Ok(mut r) => {
                idle(&mut r, 2);
                panic!("restored a car bound for stop 7");
            }
            Err(e) => assert!(format!("{e:?}").contains("SnapshotStateMismatch"), "{e:?}"),
        }
    }

    #[test]
    fn a_snapshot_without_lift_cars_is_refused_on_a_floor_with_lifts() {
        let s = GhostLobbySim::new(ghost_lobby(), RunConfig::standard(), 7).expect("valid");
        let snap = s.snapshot();
        assert!(snap.state.lifts.is_empty());
        // Before: restored fine; the first E at a lift stop then panicked
        // (`state.lifts[0]` on an empty Vec).
        assert!(GhostLobbySim::restore(two_storey(), snap).is_err());
    }

    #[test]
    fn a_snapshot_with_a_rider_in_a_missing_car_is_refused() {
        let s = sim();
        let mut snap = s.snapshot();
        snap.state.player.place = Place::Lift { lift: 3 };
        assert!(GhostLobbySim::restore(two_storey(), snap.clone()).is_err());
        snap.state.player.place = Place::Floor;
        snap.state.billy.riding = Some(3);
        assert!(GhostLobbySim::restore(two_storey(), snap.clone()).is_err());
        snap.state.billy.riding = None;
        assert!(
            GhostLobbySim::restore(two_storey(), snap).is_ok(),
            "control"
        );
    }

    #[test]
    fn the_usb_can_be_thrown_standing_at_a_lift_stop() {
        let mut s = sim();
        stand_at(&mut s, 760.0);
        s.state.player.has_usb = true;
        s.state.usb.held = true;
        let mut held = Default::default();
        step(&mut s, &[Command::ThrowUsb], &mut held);
        assert!(
            s.state.usb.thrown && !s.state.player.has_usb,
            "the lift stop swallowed the throw"
        );
    }

    // --- the lifts beside water, alarms and the kernel brain -----------------

    #[test]
    fn the_kernel_brain_perceives_nothing_through_the_lift_doors() {
        let mut s = sim();
        billy_riding_up_with_the_note(&mut s);
        s.state.note.billy_has = false;
        s.state.billy.has_note = false;
        s.state.note.held = false;
        s.state.note.x = s.state.billy.x;
        assert!(s.guard_perception().contacts.is_empty());
        s.state.billy.riding = None;
        assert!(!s.guard_perception().contacts.is_empty(), "control");
    }

    #[test]
    fn building_noise_stays_on_its_storey_and_out_of_the_car() {
        // Touching storeys, so distance alone would carry the noise across.
        let mut s = touching();
        s.def.infra = Some(crate::scenario::infra::InfraDef {
            water_zones: Vec::new(),
            alarms: Vec::new(),
        });
        let edge = s.def.storeys[0].span.1;
        s.state.billy.x = edge - 60.0;
        let noise = |x| {
            Some(crate::scenario::state::DiversionState {
                x,
                t: 1.0,
                intensity: 1.0,
            })
        };
        s.state.diversion = noise(edge + 20.0);
        assert_eq!(s.infra_investigation_target(), None, "through the floor");
        s.state.diversion = noise(edge - 20.0);
        assert!(s.infra_investigation_target().is_some(), "control");
        s.state.billy.riding = Some(0);
        assert_eq!(s.infra_investigation_target(), None, "inside the car");
    }

    // --- issue #289: power, chime, prompt --------------------------------

    /// Run the car to its stop without ticking the rest of the world,
    /// so Billy's own AI cannot move him out of the chime's reach
    /// between departure and arrival.
    fn arrive(s: &mut GhostLobbySim) {
        if let Some(trip) = &mut s.state.lifts[0].trip {
            trip.left = 0.001;
        }
        s.system_lifts();
        assert!(s.state.lifts[0].idle(), "car arrived");
    }

    fn kill_lift_power(s: &mut GhostLobbySim) {
        s.state
            .dead_nodes
            .insert(crate::scenario::floor_graph::lift_node_id("main"));
    }

    #[test]
    fn a_car_without_power_goes_nowhere() {
        let mut s = sim();
        kill_lift_power(&mut s);
        assert!(!s.lift_powered(0));
        assert!(!s.send_lift_on(0), "a wire cannot send a dead car");
        stand_at(&mut s, 760.0);
        press(&mut s);
        assert_eq!(
            s.state.player.place,
            Place::Floor,
            "nor can the infiltrator board"
        );
        assert!(s.state.lifts[0].idle(), "the car never left");
        // Billy is gated too (the recorded #289 decision): his route
        // waits at the stop instead of riding a dead car.
        s.state.billy.x = 740.0;
        let _ = s.billy_lift_route(2100.0);
        assert!(
            s.state.billy.riding.is_none(),
            "Billy cannot ride it either"
        );
        // Control: power restored, the car answers again.
        s.state.dead_nodes.clear();
        assert!(s.lift_powered(0));
        assert!(s.send_lift_on(0), "control: powered car leaves");
    }

    #[test]
    fn a_car_under_way_when_the_power_dies_still_lets_its_rider_out() {
        let mut s = sim();
        stand_at(&mut s, 760.0);
        press(&mut s);
        assert_eq!(s.state.player.place, Place::Lift { lift: 0 }, "boarded");
        kill_lift_power(&mut s);
        idle(&mut s, 60 * 3 + 2);
        assert_eq!(s.state.player.place, Place::Floor, "stepped out upstairs");
        assert_eq!(s.def.storey_at(centre(&s)), Some(1));
        assert!(!s.send_lift_on(0), "but it will not go back down dead");
    }

    #[test]
    fn an_empty_car_arriving_draws_billy_on_that_storey() {
        use crate::scenario::common::Phase;
        let mut s = sim();
        s.state.phase = Phase::Crisis;
        s.state.billy.mode = BillyMode::Assess;
        s.state.billy.belief = None;
        s.state.billy.x = 640.0; // ground floor, within distract_dist of 760
        stand_at(&mut s, 100.0);
        assert!(s.send_lift_on(0), "empty car sent up");
        arrive(&mut s);
        // Arrival upstairs: another storey, Billy is not drawn through
        // the floor.
        assert_ne!(s.state.billy.mode, BillyMode::Investigate);
        assert!(s.send_lift_on(0), "empty car sent back down");
        arrive(&mut s);
        assert_eq!(
            s.state.billy.mode,
            BillyMode::Investigate,
            "the ground-floor chime drew him"
        );
        assert!((s.state.billy.last_known_x - 760.0).abs() < 1.0);
    }

    #[test]
    fn billy_is_not_drawn_by_a_car_he_rode_himself() {
        use crate::scenario::common::Phase;
        let mut s = sim();
        s.state.phase = Phase::Crisis;
        s.state.billy.mode = BillyMode::Assess;
        s.state.billy.belief = None;
        billy_riding_up_with_the_note(&mut s);
        s.state.note.billy_has = false;
        s.state.billy.has_note = false;
        stand_at(&mut s, 100.0);
        arrive(&mut s);
        assert!(s.state.billy.riding.is_none(), "he stepped out");
        assert_ne!(
            s.state.billy.mode,
            BillyMode::Investigate,
            "his own arrival chime must not draw him"
        );
    }

    #[test]
    fn the_lift_hint_names_what_the_use_key_would_do() {
        let mut s = sim();
        stand_at(&mut s, 100.0);
        assert_eq!(s.lift_hint(), None, "away from any stop");
        stand_at(&mut s, 760.0);
        assert_eq!(s.lift_hint(), Some("E: ride the lift"), "car standing here");
        s.state.lifts[0].at = 1;
        assert_eq!(s.lift_hint(), Some("E: call the lift"), "car elsewhere");
        s.state.lifts[0].trip = Some(LiftTrip { to: 0, left: 3.0 });
        assert_eq!(s.lift_hint(), Some("Lift: on its way"));
        s.state.lifts[0].trip = None;
        kill_lift_power(&mut s);
        assert_eq!(s.lift_hint(), Some("Lift: no power"));
    }

    #[test]
    fn a_lift_controller_shares_no_address_with_water_plant() {
        let mut def = two_storey();
        // A water zone in the room the lift's first stop opens into.
        let room = def.rooms[GhostLobbySim::room_index_at(&def, 760.0)]
            .id
            .clone();
        let mut infra = crate::scenario::pump_house::pump_house()
            .infra
            .expect("infra");
        infra.alarms.clear();
        infra.water_zones.truncate(1);
        infra.water_zones[0].room = room;
        def.infra = Some(infra);
        let graph = crate::scenario::floor_graph::floor_graph(&def);
        let mut seen = std::collections::BTreeSet::new();
        for n in &graph.nodes {
            assert!(seen.insert(n.ip.to_string()), "{} reuses {}", n.id, n.ip);
        }
        assert!(graph.node("lift-main").is_some());
    }
}
