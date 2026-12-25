//! Zigzag testing across IDApTIK (wave 3): seeded routes that cross
//! aspect boundaries instead of exercising one subsystem at a time.
//!
//! A route is a deterministic sequence of aspect steps generated from a
//! seed. Each step drives the real sim through the canonical command
//! path (or injects a named fault), invariants are checked after every
//! tick, and the whole route replays byte-identically from its seed.
//! Intersection coverage counts aspect pairs co-occurring in a route and
//! is asserted complete over the fixed seed set, so a generator change
//! that stops crossing an intersection goes red. Negative controls
//! prove the checks can fail: a tampered snapshot is refused, and a
//! fault-injected route diverges from its unfaulted twin.
//!
//! Receipt format: docs/verification/zigzag-receipt.adoc (Mathesis
//! receipt fields: seed, route, invariants, coverage, digest, verdict).

mod common;
use common::Runner;
use idaptik_core::scenario::command::{Button, Command, PivotTarget};
use idaptik_core::scenario::common::{CrisisReason, DenyReason, ObjectiveStatus, Phase};
use idaptik_core::scenario::constants::{
    ALERT_DECAY_QUIET, BW_REGEN_A, BW_REGEN_B, FLOOR, STANDARD_BANDWIDTH_REGEN,
};
use idaptik_core::scenario::event::Event;
use idaptik_core::scenario::mathf::TICK_DT;
use idaptik_core::scenario::signal::sim::Seat;
use idaptik_core::scenario::state::Place;
use idaptik_core::scenario::{ActionKind, BillyMode, GhostLobbySim};
use std::collections::BTreeSet;

/// The aspects a zigzag route crosses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Aspect {
    Security,
    Network,
    Sim,
    Ai,
    Persistence,
    Ui,
}

const ASPECTS: [Aspect; 6] = [
    Aspect::Security,
    Aspect::Network,
    Aspect::Sim,
    Aspect::Ai,
    Aspect::Persistence,
    Aspect::Ui,
];

/// Deterministic route generator: a small LCG, so a seed names a route
/// exactly and replay needs nothing but the seed.
struct RouteGen(u64);

impl RouteGen {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn aspect(&mut self) -> Aspect {
        ASPECTS[(self.next() % ASPECTS.len() as u64) as usize]
    }
}

fn route(seed: u64, steps: usize) -> Vec<Aspect> {
    let mut g = RouteGen(seed ^ 0x5a49_475a_4147_0001);
    (0..steps).map(|_| g.aspect()).collect()
}

fn phase_rank(p: Phase) -> u8 {
    match p {
        Phase::Quiet => 0,
        Phase::Crisis => 1,
        Phase::Result => 2,
    }
}

/// What the invariants read after one tick. Mirrors `Obs` in
/// `verification/idris/zigzag-aspects/ZigzagAspects.idr`, which is where
/// the ownership of each invariant is stated.
#[derive(Debug, Clone, Copy)]
struct Obs {
    alert: f64,
    bandwidth: f64,
    support: f64,
    isolation: f64,
    player_x: f64,
    billy_x: f64,
    clock: f64,
    phase: Phase,
    /// Highest phase rank seen earlier on this route.
    prev_rank: u8,
    ended: bool,
    /// Snapshot, restore, snapshot again reproduced the same state.
    round_trips: bool,
}

fn within(lo: f64, hi: f64, x: f64) -> bool {
    lo <= x && x <= hi
}

/// The invariant each aspect owns. Mirrors `holds` in the Idris model;
/// `owned_invariants_match_the_idris_fixtures` checks the two agree on
/// the shared fixtures.
fn holds(aspect: Aspect, o: &Obs) -> bool {
    match aspect {
        Aspect::Security => within(0.0, 100.0, o.alert),
        Aspect::Network => within(0.0, 100.0, o.bandwidth),
        Aspect::Sim => {
            o.player_x.is_finite() && o.billy_x.is_finite() && o.clock.is_finite() && o.clock >= 0.0
        }
        Aspect::Ai => {
            within(0.0, 1.000000001, o.support)
                && o.isolation >= 0.0
                && phase_rank(o.phase) >= o.prev_rank
        }
        Aspect::Persistence => o.round_trips,
        Aspect::Ui => !o.ended || o.phase == Phase::Result,
    }
}

/// The aspects whose invariant an observation breaks, in order.
fn broken_by(o: &Obs) -> Vec<Aspect> {
    ASPECTS.iter().copied().filter(|a| !holds(*a, o)).collect()
}

fn observe(r: &Runner, prev_rank: u8) -> Obs {
    let s = r.sim.state();
    let snap = r.sim.snapshot();
    let round_trips = GhostLobbySim::restore(snap.definition.clone(), snap.clone())
        .map(|restored| restored.snapshot() == snap)
        .unwrap_or(false);
    Obs {
        alert: s.alert,
        bandwidth: s.bandwidth,
        support: s.support,
        isolation: s.isolation,
        player_x: s.player.x,
        billy_x: s.billy.x,
        clock: s.t,
        phase: s.phase,
        prev_rank,
        ended: s.ended,
        round_trips,
    }
}

/// Every aspect's invariant must hold after every tick, whatever aspect
/// drove it. A failure names the aspect that owns the broken invariant.
fn assert_invariants(r: &Runner, last_phase: &mut u8) {
    let o = observe(r, *last_phase);
    let broken = broken_by(&o);
    assert!(
        broken.is_empty(),
        "invariant broken, owned by {broken:?}: {o:?}"
    );
    *last_phase = phase_rank(o.phase);
}

/// One aspect step: 30 ticks of that aspect's pressure through the
/// canonical command path, plus its fault where the aspect has one.
/// `faults` off gives the unfaulted twin for divergence controls.
/// Returns the commands it issued, for the rules that relate a command to
/// the state change across its tick.
fn step_aspect(r: &mut Runner, aspect: Aspect, tick: u64, faults: bool) -> Vec<Command> {
    let cmds: Vec<Command> = match aspect {
        // Security: camera/door uplinks and a substation fault.
        Aspect::Security => {
            if faults && tick == 0 && !r.sim.state().dead_nodes.contains("substation") {
                // Fault injection through the persistence seam: kill the
                // substation node in a snapshot and restore it, so the
                // fault is a state the sim itself accepts.
                let mut snap = r.sim.snapshot();
                snap.state.dead_nodes.insert("substation".into());
                // The physical half of a power loss: floor darkens,
                // Billy is stunned (agents::darken's effects).
                snap.state.lights_flicker = 5.0;
                snap.state.billy.stun = snap.state.billy.stun.max(2.0);
                let def = snap.definition.clone();
                if let Ok(restored) = GhostLobbySim::restore(def, snap) {
                    r.sim = restored;
                }
            }
            vec![Command::Uplink {
                kind: ActionKind::Camera,
            }]
        }
        // Network: pivot, hack-adjacent uplinks, unpivot.
        Aspect::Network => {
            if tick == 0 {
                vec![Command::Pivot {
                    target: PivotTarget::Bridge,
                }]
            } else if tick == 15 {
                vec![Command::Uplink {
                    kind: ActionKind::Lights,
                }]
            } else {
                vec![]
            }
        }
        // Sim: movement, jump, interact.
        Aspect::Sim => match tick % 10 {
            0 => vec![Command::SetButton {
                button: Button::Right,
                down: true,
            }],
            5 => vec![Command::Jump],
            7 => vec![Command::Interact],
            9 => vec![Command::SetButton {
                button: Button::Right,
                down: false,
            }],
            _ => vec![],
        },
        // AI: tip into crisis so Billy's FSM runs under pressure.
        Aspect::Ai => {
            if tick == 0 {
                vec![Command::ForceCrisis]
            } else {
                vec![]
            }
        }
        // Persistence: snapshot/restore round-trip mid-route; the
        // restored sim must continue identically (checked by caller
        // via event-log replay of the whole route).
        Aspect::Persistence => vec![],
        // UI: pause/resume and hint-adjacent surface (lift prompt is
        // None on the canonical floor; the call itself must be safe).
        Aspect::Ui => {
            let _ = r.sim.lift_hint();
            if tick == 0 {
                vec![Command::Pause { on: true }]
            } else if tick == 2 {
                vec![Command::Pause { on: false }]
            } else {
                vec![]
            }
        }
    };
    r.step(&cmds);
    cmds
}

/// Run a seeded route; returns (event-log JSON, aspect pairs covered).
/// See `run_route_full` for what "covered" means.
fn run_route(seed: u64, faults: bool) -> (String, Vec<(Aspect, Aspect)>) {
    let (log, pairs, _) = run_route_full(seed, faults);
    (log, pairs)
}

/// Run a seeded route; returns (event-log JSON, aspect pairs covered,
/// aspect steps executed).
///
/// A pair is covered when both aspects were among the steps that
/// actually ran. A planned step the sim never reached, because the run
/// had already ended, does not count. This is label co-occurrence within
/// one route: it shows the route exercised both aspects, not that they
/// interacted (docs/verification/zigzag-receipt.adoc).
fn run_route_full(seed: u64, faults: bool) -> (String, Vec<(Aspect, Aspect)>, Vec<Aspect>) {
    let steps = route(seed, 24);
    let mut r = Runner::standard();
    let mut last_phase = 0u8;
    let mut watch = MeterWatch::start(&r);
    let mut executed: Vec<Aspect> = Vec::new();
    for aspect in &steps {
        executed.push(*aspect);
        for tick in 0..30u64 {
            let cmds = step_aspect(&mut r, *aspect, tick, faults);
            assert_invariants(&r, &mut last_phase);
            watch.check_tick(&r, &cmds);
            if r.sim.is_ended() {
                break;
            }
        }
        if *aspect == Aspect::Persistence && !r.sim.is_ended() {
            // The live run is replaced by its own snapshot, restored. The
            // steps that follow run on the restored sim, so a restore that
            // loses or alters anything shows up in the route, not only in
            // a throwaway copy.
            let snap = r.sim.snapshot();
            let def = snap.definition.clone();
            r.sim = GhostLobbySim::restore(def, snap).expect("snapshot restores");
            assert_invariants(&r, &mut last_phase);
            watch.check_tick(&r, &[]);
        }
        if r.sim.is_ended() {
            break;
        }
    }
    let mut pairs = Vec::new();
    for a in ASPECTS {
        for b in ASPECTS {
            if a < b && executed.contains(&a) && executed.contains(&b) {
                pairs.push((a, b));
            }
        }
    }
    (serde_json::to_string(&r.log).unwrap(), pairs, executed)
}

#[test]
fn seeded_routes_replay_byte_identically() {
    for seed in [1u64, 7, 42, 123456, 0xdead_beef] {
        let (a, _) = run_route(seed, true);
        let (b, _) = run_route(seed, true);
        assert_eq!(a, b, "seed {seed} route must replay identically");
        assert!(a.len() > 2, "seed {seed} produced events");
    }
}

#[test]
fn intersection_coverage_is_complete_over_the_seed_set() {
    let mut covered = std::collections::BTreeSet::new();
    for seed in 0..64u64 {
        let (_, pairs) = run_route(seed, true);
        covered.extend(pairs);
    }
    // 6 aspects => 15 unordered pairs; over the seed set, every pair must
    // co-occur among the steps that ran. This guards the generator and the
    // route length; it is not a measure of interaction between aspects.
    assert_eq!(covered.len(), 15, "missing intersections: {covered:?}");
}

#[test]
fn fault_injection_diverges_from_the_unfaulted_twin() {
    // Negative control: if the substation fault stopped mattering, the
    // faulted and unfaulted routes would agree and this goes red.
    let mut diverged = false;
    for seed in 0..16u64 {
        let (faulted, _) = run_route(seed, true);
        let (clean, _) = run_route(seed, false);
        diverged |= faulted != clean;
    }
    assert!(diverged, "fault injection must change at least one route");
}

#[test]
fn tampered_snapshot_is_refused() {
    // Negative control for the persistence aspect: restore must be able
    // to fail, or the round-trip above proves nothing.
    let mut r = Runner::standard();
    r.idle(30);
    let mut snap = r.sim.snapshot();
    snap.state.player.x = f64::NAN;
    let def = snap.definition.clone();
    // Either refusal, or a restored sim whose invariants the harness
    // would catch: NaN must not silently become a playable position.
    match GhostLobbySim::restore(def, snap) {
        Err(_) => {}
        Ok(restored) => assert!(
            !restored.state().player.x.is_finite(),
            "tamper either refused or visible to invariant checks"
        ),
    }
}

/// Negative control for the coverage count: a planned step that never ran
/// must not be counted. Some seed in the set ends early enough that its
/// plan names an aspect the run never reached; counting from the plan
/// would then report more pairs than counting from what ran.
#[test]
fn coverage_counts_only_steps_that_ran() {
    let mut cut_short = 0;
    let mut plan_overcounts = 0;
    for seed in 0..64u64 {
        let plan = route(seed, 24);
        let (_, pairs, executed) = run_route_full(seed, true);
        assert!(executed.len() <= plan.len());
        assert_eq!(
            executed[..],
            plan[..executed.len()],
            "seed {seed}: ran a prefix of its plan"
        );
        for (a, b) in &pairs {
            assert!(
                executed.contains(a) && executed.contains(b),
                "seed {seed}: counted an unrun aspect"
            );
        }
        if executed.len() < plan.len() {
            cut_short += 1;
        }
        let planned = ASPECTS.iter().filter(|a| plan.contains(a)).count();
        let ran = ASPECTS.iter().filter(|a| executed.contains(a)).count();
        if ran < planned {
            plan_overcounts += 1;
        }
    }
    assert!(
        cut_short > 0,
        "no route in the seed set ends early: the control tests nothing"
    );
    assert!(
        plan_overcounts > 0,
        "no route drops an aspect by ending early: the control tests nothing"
    );
}

#[test]
fn receipt_fields_are_stable_for_a_fixed_seed() {
    // Mathesis receipt shape (docs/verification/zigzag-receipt.adoc):
    // seed + route + coverage + digest, reproducible from the seed.
    let (log, pairs, executed) = run_route_full(42, true);
    let digest = log.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    let receipt = serde_json::json!({
        "schema": "idaptik/zigzag-receipt/v1",
        "seed": 42,
        "route": route(42, 24).iter().map(|a| format!("{a:?}")).collect::<Vec<_>>(),
        "steps_executed": executed.len(),
        "intersections_covered": pairs.len(),
        "event_log_fnv1a64": format!("{digest:016x}"),
        "verdict": "pass",
    });
    assert_eq!(receipt["schema"], "idaptik/zigzag-receipt/v1");
    assert_eq!(receipt["route"].as_array().unwrap().len(), 24);
    let (log2, _) = run_route(42, true);
    assert_eq!(log, log2, "receipt digest reproducible from seed alone");
}

// --- issue #313: chaos widening -------------------------------------------
// Fault classes beyond the substation, injected through the same
// snapshot seam (a state the sim itself accepts), each with a counter
// and a negative control. Aspects beyond core are crossed by routing
// the fault through a seeded route, not by poking one subsystem.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    Substation,
    ClockJump,
    IoDrop,
    LiftPower,
}

const FAULTS: [Fault; 4] = [
    Fault::Substation,
    Fault::ClockJump,
    Fault::IoDrop,
    Fault::LiftPower,
];

fn inject(r: &mut Runner, fault: Fault) {
    let mut snap = r.sim.snapshot();
    match fault {
        Fault::Substation => {
            snap.state.dead_nodes.insert("substation".into());
            snap.state.lights_flicker = 5.0;
            snap.state.billy.stun = snap.state.billy.stun.max(2.0);
        }
        // Clock fault: wall-clock leaps forward; phase monotonicity and
        // finite-time invariants must still hold on every later tick.
        Fault::ClockJump => snap.state.t += 45.0,
        // IO fault: uplink bandwidth collapses to zero mid-route.
        Fault::IoDrop => snap.state.bandwidth = 0.0,
        // Lift-power fault (#289 rule under chaos): car cannot be sent.
        Fault::LiftPower => {
            snap.state
                .dead_nodes
                .insert(idaptik_core::scenario::floor_graph::lift_node_id("main"));
        }
    }
    let def = snap.definition.clone();
    if let Ok(restored) = GhostLobbySim::restore(def, snap) {
        r.sim = restored;
    }
}

fn run_with_fault(
    seed: u64,
    fault: Option<Fault>,
) -> (String, std::collections::BTreeMap<Fault, usize>) {
    let steps = route(seed, 24);
    let mut r = Runner::standard();
    let mut last_phase = 0u8;
    let mut counters = std::collections::BTreeMap::new();
    for (i, aspect) in steps.iter().enumerate() {
        if i == 6
            && let Some(f) = fault
        {
            inject(&mut r, f);
            *counters.entry(f).or_insert(0) += 1;
        }
        for tick in 0..30u64 {
            let _ = step_aspect(&mut r, *aspect, tick, false);
            assert_invariants(&r, &mut last_phase);
            if r.sim.is_ended() {
                break;
            }
        }
        if r.sim.is_ended() {
            break;
        }
    }
    (serde_json::to_string(&r.log).unwrap(), counters)
}

#[test]
fn every_fault_class_is_injected_and_counted() {
    for fault in FAULTS {
        let (_, counters) = run_with_fault(42, Some(fault));
        assert_eq!(counters.get(&fault), Some(&1), "{fault:?} counter");
    }
    let (_, none) = run_with_fault(42, None);
    assert!(none.is_empty(), "unfaulted twin injects nothing");
}

#[test]
fn clock_and_io_faults_diverge_from_the_unfaulted_twin() {
    // Negative controls: if a fault class stopped mattering, faulted
    // and clean routes would agree and this goes red. ClockJump may
    // legitimately leave the event log unchanged (time is not an
    // event), so its control is the state clock itself.
    // IO drop control is state-visible: bandwidth is zero immediately
    // after injection (it regenerates, so the event log may agree).
    let mut rio = Runner::standard();
    rio.idle(30);
    inject(&mut rio, Fault::IoDrop);
    assert_eq!(
        rio.sim.state().bandwidth,
        0.0,
        "IO drop is visible, not absorbed"
    );
    let mut r = Runner::standard();
    r.idle(30);
    let before = r.sim.state().t;
    inject(&mut r, Fault::ClockJump);
    assert!(
        r.sim.state().t >= before + 45.0,
        "clock jump is visible, not absorbed"
    );
    let mut r2 = Runner::standard();
    inject(&mut r2, Fault::LiftPower);
    assert!(
        !r2.sim.lift_powered(0),
        "lift power fault gates the car (#289)"
    );
}

// --- Aspect-owned invariants ---------------------------------------------
// The same rows as the fixtures in
// verification/idris/zigzag-aspects/ZigzagAspects.idr: one sound
// observation, then one per aspect that breaks that aspect's invariant and
// no other. The two tables are kept in step by hand until a shared fixture
// runner exists.

fn sound_obs() -> Obs {
    Obs {
        alert: 10.0,
        bandwidth: 50.0,
        support: 0.5,
        isolation: 0.0,
        player_x: 100.0,
        billy_x: 200.0,
        clock: 3.5,
        phase: Phase::Crisis,
        prev_rank: 1,
        ended: false,
        round_trips: true,
    }
}

#[test]
fn owned_invariants_match_the_idris_fixtures() {
    let sound = sound_obs();
    let fixtures: [(&str, Obs, &[Aspect]); 8] = [
        ("sound", sound, &[]),
        (
            "badAlert",
            Obs {
                alert: 150.0,
                ..sound
            },
            &[Aspect::Security],
        ),
        (
            "badBandwidth",
            Obs {
                bandwidth: -1.0,
                ..sound
            },
            &[Aspect::Network],
        ),
        (
            "badPosition",
            Obs {
                player_x: f64::NAN,
                ..sound
            },
            &[Aspect::Sim],
        ),
        (
            "badSupport",
            Obs {
                support: 2.0,
                ..sound
            },
            &[Aspect::Ai],
        ),
        (
            "phaseWentBack",
            Obs {
                phase: Phase::Quiet,
                prev_rank: 1,
                ..sound
            },
            &[Aspect::Ai],
        ),
        (
            "badRoundTrip",
            Obs {
                round_trips: false,
                ..sound
            },
            &[Aspect::Persistence],
        ),
        (
            "endedEarly",
            Obs {
                ended: true,
                ..sound
            },
            &[Aspect::Ui],
        ),
    ];
    for (name, obs, owners) in fixtures {
        assert_eq!(broken_by(&obs), owners, "fixture {name}");
    }
}

/// The per-tick check must be able to fail, and must name the owner: a
/// state tampered through the snapshot seam is charged to Security.
#[test]
fn a_broken_invariant_names_its_owner() {
    let mut r = Runner::standard();
    r.step(&[]);
    let mut snap = r.sim.snapshot();
    snap.state.alert = 150.0;
    let def = snap.definition.clone();
    let Ok(restored) = GhostLobbySim::restore(def, snap) else {
        panic!(
            "the snapshot seam refused the tampered alert: this control no longer reaches the invariant"
        );
    };
    r.sim = restored;
    assert_eq!(broken_by(&observe(&r, 0)), [Aspect::Security]);
}

/// A paused run must stay paused through snapshot and restore: the
/// snapshot carries the flag, the restored run honours it, and the clock
/// does not move until the run is resumed.
#[test]
fn a_paused_run_stays_paused_through_snapshot_and_restore() {
    let mut r = Runner::standard();
    r.step(&[]);
    r.step(&[Command::Pause { on: true }]);
    assert!(r.sim.is_paused(), "the pause took effect");
    let snap = r.sim.snapshot();
    assert!(snap.paused, "the snapshot records the pause");
    let def = snap.definition.clone();
    r.sim = GhostLobbySim::restore(def, snap).expect("snapshot restores");
    assert!(r.sim.is_paused(), "the restored run is still paused");
    let before = r.sim.state().t;
    r.step(&[]);
    assert_eq!(
        r.sim.state().t,
        before,
        "a paused run's clock does not move"
    );
}

// --- Meter transitions ----------------------------------------------------
// `alert` and `bandwidth` are clamped to 0..100 by the simulation on every
// tick, so the range checks in `holds` cannot fail on a state the simulation
// produced. What can fail is how far, and which way, one tick moves a meter.
// Mirrors `Tick`, `TickFacts`, `classify`, `Trans` and `holdsT` in the Idris
// model; `meter_transitions_match_the_idris_fixtures` checks the two agree.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tick {
    Frozen,
    Quiet,
    Uplink,
    Other,
}

#[derive(Debug, Clone, Copy)]
struct TickFacts {
    clock_moved: bool,
    /// Events the tick emitted.
    events: usize,
    /// Accepted uplink actions among them.
    uplinks: usize,
    /// Other bandwidth-spending events among them.
    other_spend: usize,
    feed_open: bool,
    alarm_sounding: bool,
}

fn classify(f: TickFacts) -> Tick {
    if !f.clock_moved {
        Tick::Frozen
    } else if f.events == 0 && !f.feed_open && !f.alarm_sounding {
        Tick::Quiet
    } else if f.uplinks == 1 && f.events >= 1 && f.other_spend == 0 && !f.feed_open {
        Tick::Uplink
    } else {
        Tick::Other
    }
}

/// The meters before and after one tick.
#[derive(Debug, Clone, Copy)]
struct Trans {
    tick: Tick,
    bw_before: f64,
    bw_after: f64,
    alert_before: f64,
    alert_after: f64,
    max_before: f64,
    max_after: f64,
    /// Cost of the accepted uplink action; read only on an uplink tick.
    cost: f64,
    /// Most bandwidth one tick can restore.
    regen_cap: f64,
    /// Most alert one tick can shed.
    decay_cap: f64,
}

/// Allowance for floating-point rounding.
const EPS: f64 = 1.0e-9;

fn bandwidth_moves(t: &Trans) -> bool {
    let fall = t.bw_before - t.bw_after;
    match t.tick {
        Tick::Frozen => fall.abs() <= EPS,
        Tick::Quiet => t.bw_after >= t.bw_before - EPS && -fall <= t.regen_cap + EPS,
        Tick::Uplink => {
            t.bw_before >= t.cost - EPS
                && fall <= t.cost + EPS
                && fall >= t.cost - t.regen_cap - EPS
        }
        Tick::Other => true,
    }
}

/// The recorded maximum is taken early in a tick, so a rise later in the
/// same tick (the crisis timer firing, for one) reaches it a tick late. It
/// may therefore trail the alert, by no more than one tick of decay.
fn alert_moves(t: &Trans) -> bool {
    t.max_after >= t.max_before
        && t.max_after >= t.alert_before - t.decay_cap - EPS
        && match t.tick {
            Tick::Frozen => (t.alert_after - t.alert_before).abs() <= EPS,
            Tick::Quiet => {
                t.alert_after <= t.alert_before + EPS
                    && t.alert_before - t.alert_after <= t.decay_cap + EPS
            }
            Tick::Uplink | Tick::Other => true,
        }
}

/// The transition invariant each aspect owns. Network owns how bandwidth
/// moves and Security how alert moves; the others own none yet.
fn holds_t(aspect: Aspect, t: &Trans) -> bool {
    match aspect {
        Aspect::Network => bandwidth_moves(t),
        Aspect::Security => alert_moves(t),
        _ => true,
    }
}

fn broken_by_t(t: &Trans) -> Vec<Aspect> {
    ASPECTS
        .iter()
        .copied()
        .filter(|a| !holds_t(*a, t))
        .collect()
}

/// Remembers the meters and the event log's length at the last check, and
/// which alarms are sounding, so that each check sees one tick.
struct MeterWatch {
    clock: f64,
    bandwidth: f64,
    alert: f64,
    max_alert: f64,
    log_len: usize,
    feed_open: bool,
    sounding: BTreeSet<String>,
    cds: [f64; 4],
    paused: bool,
    phase: Phase,
    body: BodyBefore,
    ended: bool,
    ledger: Ledger,
    opened: bool,
}

fn feed_open(r: &Runner) -> bool {
    let feeds = &r.sim.state().feeds;
    feeds.of(Seat::Hacker).is_some() || feeds.of(Seat::Infiltrator).is_some()
}

impl MeterWatch {
    fn start(r: &Runner) -> Self {
        let s = r.sim.state();
        let mut w = MeterWatch {
            clock: s.t,
            bandwidth: s.bandwidth,
            alert: s.alert,
            max_alert: s.max_alert,
            log_len: 0,
            feed_open: feed_open(r),
            sounding: BTreeSet::new(),
            cds: cooldowns(r),
            paused: r.sim.is_paused(),
            phase: r.sim.state().phase,
            body: BodyBefore::of(r),
            ended: r.sim.is_ended(),
            ledger: r.sim.state().objective_ledger,
            opened: false,
        };
        w.note_alarms(&r.log);
        w.log_len = r.log.len();
        w
    }

    fn note_alarms(&mut self, events: &[Event]) {
        for e in events {
            if let Event::AlarmChanged {
                alarm, sounding, ..
            } = e
            {
                if *sounding {
                    self.sounding.insert(alarm.clone());
                } else {
                    self.sounding.remove(alarm);
                }
            }
        }
    }

    /// The meter transition and the four timer transitions since the last
    /// call, and move on.
    fn observe(&mut self, r: &Runner) -> (Trans, [CdTrans; 4]) {
        let s = r.sim.state();
        let events = &r.log[self.log_len..];
        let mut uplinks = 0;
        let mut other_spend = 0;
        let mut cost = 0.0;
        for e in events {
            match e {
                Event::UplinkAction { kind } => {
                    uplinks += 1;
                    cost = r
                        .sim
                        .definition()
                        .actions
                        .get(kind)
                        .map(|spec| spec.cost)
                        .unwrap_or(0.0);
                }
                Event::NetHackAction { .. }
                | Event::RescueUsed
                | Event::Signal { .. }
                | Event::Power { .. }
                | Event::Mole { .. }
                | Event::FeedOpened { .. } => other_spend += 1,
                _ => {}
            }
        }
        let was_sounding = !self.sounding.is_empty();
        let feed_now = feed_open(r);
        let facts = TickFacts {
            clock_moved: s.t != self.clock,
            events: events.len(),
            uplinks,
            other_spend,
            feed_open: self.feed_open || feed_now,
            alarm_sounding: was_sounding,
        };
        let t = Trans {
            tick: classify(facts),
            bw_before: self.bandwidth,
            bw_after: s.bandwidth,
            alert_before: self.alert,
            alert_after: s.alert,
            max_before: self.max_alert,
            max_after: s.max_alert,
            cost,
            regen_cap: STANDARD_BANDWIDTH_REGEN * (BW_REGEN_A + BW_REGEN_B) * TICK_DT,
            decay_cap: ALERT_DECAY_QUIET * TICK_DT,
        };
        let now = cooldowns(r);
        let timers: [CdTrans; 4] = std::array::from_fn(|i| {
            let kind = ActionKind::ALL[i];
            CdTrans {
                clock_moved: facts.clock_moved,
                accepted: events
                    .iter()
                    .any(|e| matches!(e, Event::UplinkAction { kind: k } if *k == kind)),
                cd_before: self.cds[i],
                cd_after: now[i],
                cooldown: r
                    .sim
                    .definition()
                    .actions
                    .get(&kind)
                    .map(|spec| spec.cooldown)
                    .unwrap_or(0.0),
                dt: TICK_DT,
            }
        });
        self.cds = now;
        let events = events.to_vec();
        self.note_alarms(&events);
        self.clock = s.t;
        self.bandwidth = s.bandwidth;
        self.alert = s.alert;
        self.max_alert = s.max_alert;
        self.log_len = r.log.len();
        self.feed_open = feed_now;
        (t, timers)
    }

    /// `check`, and before it the event rules, which need the commands the
    /// tick was given.
    fn check_tick(&mut self, r: &Runner, cmds: &[Command]) {
        let events = self.observe_events(r, cmds);
        let broken = broken_by_events(&events);
        assert!(
            broken.is_empty(),
            "invariant broken, owned by {broken:?}: {events:?}"
        );
        self.check(r, last_pause(cmds));
    }

    /// Every aspect's transition invariant must hold across every tick. A
    /// failure names the aspect that owns the broken invariant.
    fn check(&mut self, r: &Runner, pause_command: Option<bool>) {
        let body = self.observe_body(r, pause_command);
        let (pause, phase) = self.observe_command(r, pause_command);
        let (t, timers) = self.observe(r);
        let broken = broken_by_t(&t);
        assert!(
            broken.is_empty(),
            "invariant broken, owned by {broken:?}: {t:?}"
        );
        for timer in &timers {
            let broken = broken_by_cd(timer);
            assert!(
                broken.is_empty(),
                "invariant broken, owned by {broken:?}: {timer:?}"
            );
        }
        let broken = broken_by_command(&pause, &phase);
        assert!(
            broken.is_empty(),
            "invariant broken, owned by {broken:?}: {pause:?} {phase:?}"
        );
        let broken = broken_by_body(&body);
        assert!(
            broken.is_empty(),
            "invariant broken, owned by {broken:?}: {body:?}"
        );
    }

    /// The tick since the last call, as the body rules read it. Call before
    /// `observe_command` and `observe`, which move the cursors on.
    fn observe_body(&mut self, r: &Runner, pause_command: Option<bool>) -> BodyTrans {
        let s = r.sim.state();
        let def = r.sim.definition();
        let events = &r.log[self.log_len..];
        let now = BodyBefore::of(r);
        let was = &self.body;
        let paused_after = r.sim.is_paused();
        let clock_moved = s.t != self.clock;
        let on_floor = was.on_floor && now.on_floor;
        let player_exempt = !on_floor
            || events
                .iter()
                .any(|e| matches!(e, Event::FieldAgentCrossedDoor { .. }));
        let guard_exempt = was.guard_riding
            || now.guard_riding
            || events
                .iter()
                .any(|e| matches!(e, Event::BillyBadgedDoor { .. } | Event::CrisisBegan { .. }));
        let t = BodyTrans {
            clock_moved,
            state_same: was.state == now.state,
            stays_paused: self.paused && paused_after && pause_command != Some(false),
            snap_step: !clock_moved && !self.paused && !paused_after,
            on_floor,
            feet: s.player.y + def.player.h,
            floor_line: FLOOR,
            grounded: s.player.grounded,
            vy: s.player.vy,
            player_crossed: !player_exempt
                && crossed_a_closed_door(
                    &was.doors,
                    &now.doors,
                    was.player_centre,
                    now.player_centre,
                ),
            guard_crossed: !guard_exempt
                && crossed_a_closed_door(
                    &was.doors,
                    &now.doors,
                    was.guard_centre,
                    now.guard_centre,
                ),
            mode_links: events
                .iter()
                .filter_map(|e| match e {
                    Event::BillyStateChanged { from, to } => Some((*from, *to)),
                    _ => None,
                })
                .collect(),
            mode_before: was.mode,
            mode_after: now.mode,
            speed_before: was.speed,
            speed_after: now.speed,
            vx_after: s.billy.vx,
            facing: s.billy.facing,
            riding: was.guard_riding || now.guard_riding,
        };
        self.body = now;
        t
    }

    /// The paused flag and the phase since the last call, with the pause
    /// command issued and the phase events emitted in between. Call before
    /// `observe`, which moves the event cursor on.
    fn observe_command(
        &mut self,
        r: &Runner,
        pause_command: Option<bool>,
    ) -> (PauseTrans, PhaseTrans) {
        let events = &r.log[self.log_len..];
        let pause = PauseTrans {
            paused_before: self.paused,
            command: pause_command,
            paused_after: r.sim.is_paused(),
        };
        let phase = PhaseTrans {
            phase_before: self.phase,
            links: events
                .iter()
                .filter_map(|e| match e {
                    Event::PhaseChanged { from, to, .. } => Some((*from, *to)),
                    _ => None,
                })
                .collect(),
            crisis_began: events
                .iter()
                .filter(|e| matches!(e, Event::CrisisBegan { .. }))
                .count(),
            phase_after: r.sim.state().phase,
        };
        self.paused = pause.paused_after;
        self.phase = phase.phase_after;
        (pause, phase)
    }
}

fn quiet_trans() -> Trans {
    Trans {
        tick: Tick::Quiet,
        bw_before: 50.0,
        bw_after: 50.125,
        alert_before: 10.0,
        alert_after: 9.9921875,
        max_before: 12.0,
        max_after: 12.0,
        cost: 0.0,
        regen_cap: 0.125,
        decay_cap: 0.0078125,
    }
}

#[test]
fn meter_transitions_match_the_idris_fixtures() {
    let quiet = quiet_trans();
    let frozen = Trans {
        tick: Tick::Frozen,
        bw_after: 50.0,
        alert_after: 10.0,
        ..quiet
    };
    let uplink = Trans {
        tick: Tick::Uplink,
        bw_after: 42.0,
        alert_after: 12.5,
        max_after: 12.5,
        cost: 8.0,
        ..quiet
    };
    let net: &[Aspect] = &[Aspect::Network];
    let sec: &[Aspect] = &[Aspect::Security];
    #[rustfmt::skip]
    let fixtures: [(&str, Trans, &[Aspect]); 16] = [
        ("quietHolds", quiet, &[]),
        ("frozenHolds", frozen, &[]),
        ("uplinkHolds", uplink, &[]),
        ("drainIsNetwork", Trans { bw_after: 49.5, ..quiet }, net),
        ("surgeIsNetwork", Trans { bw_after: 51.0, ..quiet }, net),
        ("riseIsSecurity", Trans { alert_after: 10.5, ..quiet }, sec),
        ("plungeIsSecurity", Trans { alert_after: 9.0, ..quiet }, sec),
        ("frozenBandwidthIsNetwork", Trans { bw_after: 50.125, ..frozen }, net),
        ("frozenAlertIsSecurity", Trans { alert_after: 9.9921875, ..frozen }, sec),
        ("unaffordableIsNetwork", Trans { bw_before: 4.0, bw_after: 0.0, ..uplink }, net),
        ("doubleChargeIsNetwork", Trans { bw_after: 34.0, ..uplink }, net),
        ("freeActionIsNetwork", Trans { bw_after: 50.0, ..uplink }, net),
        ("maxFellIsSecurity", Trans { max_after: 11.0, ..quiet }, sec),
        ("lateRiseHolds", Trans { max_after: 12.0, ..uplink }, &[]),
        ("maxLagsTooFarIsSecurity", Trans { alert_before: 13.0, alert_after: 13.5, ..uplink }, sec),
        (
            "otherIsUnchecked",
            Trans { tick: Tick::Other, bw_after: 0.0, alert_after: 90.0, max_after: 90.0, ..quiet },
            &[],
        ),
    ];
    for (name, t, owners) in fixtures {
        assert_eq!(broken_by_t(&t), owners, "fixture {name}");
    }

    let facts = |clock_moved, events, uplinks, other_spend, feed_open, alarm_sounding| TickFacts {
        clock_moved,
        events,
        uplinks,
        other_spend,
        feed_open,
        alarm_sounding,
    };
    let classes = [
        (
            "pausedIsFrozen",
            facts(false, 1, 0, 0, false, false),
            Tick::Frozen,
        ),
        (
            "silentIsQuiet",
            facts(true, 0, 0, 0, false, false),
            Tick::Quiet,
        ),
        (
            "alarmIsNotQuiet",
            facts(true, 0, 0, 0, false, true),
            Tick::Other,
        ),
        (
            "feedIsNotQuiet",
            facts(true, 0, 0, 0, true, false),
            Tick::Other,
        ),
        (
            "oneUplinkIsUplink",
            facts(true, 3, 1, 0, false, false),
            Tick::Uplink,
        ),
        (
            "uplinkWithOtherSpendIsOther",
            facts(true, 3, 1, 1, false, false),
            Tick::Other,
        ),
        (
            "chatterIsOther",
            facts(true, 2, 0, 0, false, false),
            Tick::Other,
        ),
    ];
    for (name, f, want) in classes {
        assert_eq!(classify(f), want, "fixture {name}");
    }
}

/// The transition check must be able to fail on a real run, and must name
/// the owner: bandwidth taken away through the snapshot seam, with no tick
/// in between, is charged to Network.
#[test]
fn a_broken_meter_transition_names_its_owner() {
    let mut r = Runner::standard();
    r.step(&[]);
    let mut watch = MeterWatch::start(&r);
    let mut snap = r.sim.snapshot();
    snap.state.bandwidth -= 10.0;
    let def = snap.definition.clone();
    let Ok(restored) = GhostLobbySim::restore(def, snap) else {
        panic!("the snapshot seam refused the edit: this control no longer reaches the invariant");
    };
    r.sim = restored;
    let (t, _) = watch.observe(&r);
    assert_eq!(t.tick, Tick::Frozen);
    assert_eq!(broken_by_t(&t), [Aspect::Network]);
}

/// An uplink the run cannot afford is denied, and the meters move as a
/// tick with no accepted action allows. The run is put below the camera
/// cost through the snapshot seam, after a pivot gives the uplink a route.
/// This is the only check here that reaches the bandwidth gate.
#[test]
fn an_uplink_the_run_cannot_afford_is_denied() {
    let mut r = Runner::standard();
    r.step(&[Command::Pivot {
        target: PivotTarget::Bridge,
    }]);
    let mut snap = r.sim.snapshot();
    snap.state.bandwidth = 5.0;
    let def = snap.definition.clone();
    r.sim = GhostLobbySim::restore(def, snap).expect("snapshot restores");
    let mut watch = MeterWatch::start(&r);
    let before = r.log.len();
    r.step(&[Command::Uplink {
        kind: ActionKind::Camera,
    }]);
    let tick = &r.log[before..];
    assert!(
        tick.iter().any(|e| matches!(e, Event::UplinkDenied { .. })),
        "the uplink was denied: {tick:?}"
    );
    assert!(
        !tick.iter().any(|e| matches!(e, Event::UplinkAction { .. })),
        "no uplink was accepted: {tick:?}"
    );
    watch.check_tick(
        &r,
        &[Command::Uplink {
            kind: ActionKind::Camera,
        }],
    );
}

// --- Cooldown timers ------------------------------------------------------
// Each uplink kind has a countdown, `max(0, cd - dt)` every tick, set to
// the kind's cooldown when an uplink of that kind is accepted. Mirrors
// `CdTrans` and `cooldownMoves` in the Idris model;
// `cooldowns_match_the_idris_fixtures` checks the two agree. Every tick of
// every kind is covered: the timer was set, or counted down, or the clock
// stood still.

/// One kind's timer before and after one tick.
#[derive(Debug, Clone, Copy)]
struct CdTrans {
    clock_moved: bool,
    /// An uplink of this kind was accepted during the tick.
    accepted: bool,
    cd_before: f64,
    cd_after: f64,
    /// The kind's configured cooldown.
    cooldown: f64,
    /// One tick.
    dt: f64,
}

fn cooldown_moves(t: &CdTrans) -> bool {
    t.cd_after >= -EPS
        && t.cd_after <= t.cooldown + EPS
        && if !t.clock_moved {
            (t.cd_after - t.cd_before).abs() <= EPS
        } else if t.accepted {
            t.cd_before <= EPS && t.cd_after >= t.cooldown - t.dt - EPS
        } else {
            (t.cd_after - (t.cd_before - t.dt).max(0.0)).abs() <= EPS
        }
}

/// Network owns the cooldown rule, with the bandwidth rule.
fn broken_by_cd(t: &CdTrans) -> Vec<Aspect> {
    if cooldown_moves(t) {
        Vec::new()
    } else {
        vec![Aspect::Network]
    }
}

fn cooldowns(r: &Runner) -> [f64; 4] {
    ActionKind::ALL.map(|k| r.sim.state().actions.get(&k).map(|a| a.cd).unwrap_or(0.0))
}

#[test]
fn cooldowns_match_the_idris_fixtures() {
    let counting = CdTrans {
        clock_moved: true,
        accepted: false,
        cd_before: 2.0,
        cd_after: 1.75,
        cooldown: 4.0,
        dt: 0.25,
    };
    let accepted = CdTrans {
        accepted: true,
        cd_before: 0.0,
        cd_after: 3.75,
        ..counting
    };
    let net: &[Aspect] = &[Aspect::Network];
    #[rustfmt::skip]
    let fixtures: [(&str, CdTrans, &[Aspect]); 14] = [
        ("countingHolds", counting, &[]),
        ("acceptedHolds", accepted, &[]),
        ("restingHolds", CdTrans { cd_before: 0.0, cd_after: 0.0, ..counting }, &[]),
        ("lastTickHolds", CdTrans { cd_before: 0.125, cd_after: 0.0, ..counting }, &[]),
        ("frozenTimerHolds", CdTrans { clock_moved: false, cd_after: 2.0, ..counting }, &[]),
        ("setAtFullHolds", CdTrans { cd_after: 4.0, ..accepted }, &[]),
        ("stuckIsNetwork", CdTrans { cd_after: 2.0, ..counting }, net),
        ("tooFastIsNetwork", CdTrans { cd_after: 1.5, ..counting }, net),
        ("roseUnaskedIsNetwork", CdTrans { cd_after: 3.0, ..counting }, net),
        ("frozenTimerMovedIsNetwork", CdTrans { clock_moved: false, ..counting }, net),
        ("notSetIsNetwork", CdTrans { cd_after: 0.0, ..accepted }, net),
        ("acceptedOnCooldownIsNetwork", CdTrans { cd_before: 1.0, ..accepted }, net),
        ("aboveCooldownIsNetwork", CdTrans { cd_after: 5.0, ..accepted }, net),
        ("negativeIsNetwork", CdTrans { cd_before: 0.0, cd_after: -1.0, ..counting }, net),
    ];
    for (name, t, owners) in fixtures {
        assert_eq!(broken_by_cd(&t), owners, "fixture {name}");
    }
}

/// The cooldown check must be able to fail on a real run, and must name
/// the owner: a timer raised through the snapshot seam, with no uplink
/// accepted, is charged to Network.
#[test]
fn a_broken_cooldown_names_its_owner() {
    let mut r = Runner::standard();
    r.step(&[]);
    let mut watch = MeterWatch::start(&r);
    let mut snap = r.sim.snapshot();
    let Some(camera) = snap.state.actions.get_mut(&ActionKind::Camera) else {
        panic!("no camera timer: this control no longer reaches the invariant");
    };
    camera.cd = 3.0;
    let def = snap.definition.clone();
    let Ok(restored) = GhostLobbySim::restore(def, snap) else {
        panic!("the snapshot seam refused the edit: this control no longer reaches the invariant");
    };
    r.sim = restored;
    let (_, timers) = watch.observe(&r);
    let broken: Vec<Aspect> = timers.iter().flat_map(broken_by_cd).collect();
    assert_eq!(broken, [Aspect::Network]);
}

/// A long run of unchanged code, as a reach test for the rules themselves:
/// a pivot gives the uplink a route, then a camera uplink is asked for on
/// every tick. It reaches accepted uplinks, timers counting down, denials
/// for cooldown, the crisis and the end of the run, none of which may break
/// a rule. The state invariants are checked too, on every tick.
#[test]
fn every_rule_holds_on_a_long_run() {
    let mut r = Runner::standard();
    r.step(&[Command::Pivot {
        target: PivotTarget::Bridge,
    }]);
    let mut watch = MeterWatch::start(&r);
    let mut last_phase = 0u8;
    for _ in 0..6000 {
        if r.sim.is_ended() {
            break;
        }
        r.step(&[Command::Uplink {
            kind: ActionKind::Camera,
        }]);
        assert_invariants(&r, &mut last_phase);
        watch.check_tick(
            &r,
            &[Command::Uplink {
                kind: ActionKind::Camera,
            }],
        );
    }
    let accepted = r.count(|e| matches!(e, Event::UplinkAction { .. }));
    let denied = r.count(|e| {
        matches!(
            e,
            Event::UplinkDenied {
                reason: DenyReason::Cooldown,
                ..
            }
        )
    });
    assert!(accepted >= 2, "the run accepted uplinks: {accepted}");
    assert!(
        denied >= 1,
        "the run denied an uplink for cooldown: {denied}"
    );
    assert!(
        r.saw(|e| matches!(e, Event::CrisisBegan { .. })),
        "the run reached the crisis"
    );
}

// --- What a command may do ------------------------------------------------
// Two exact rules relating a command, or an event, to the change in state
// across the tick that carried it. Mirrors `PauseTrans`, `PhaseTrans`,
// `pauseObeys` and `phaseObeys` in the Idris model;
// `command_rules_match_the_idris_fixtures` checks the two agree.

/// The paused flag across one tick or one snapshot-and-restore.
#[derive(Debug, Clone, Copy)]
struct PauseTrans {
    paused_before: bool,
    /// The last pause command issued, if any: `Some(true)` pauses.
    command: Option<bool>,
    paused_after: bool,
}

/// The run is paused exactly when the last pause command said so; with no
/// pause command, exactly when it was paused before.
fn pause_obeys(t: &PauseTrans) -> bool {
    t.paused_after == t.command.unwrap_or(t.paused_before)
}

/// The phase across one tick, with the phase-change events it emitted.
#[derive(Debug, Clone)]
struct PhaseTrans {
    phase_before: Phase,
    /// Each phase-change event, as (from, to), in the order emitted.
    links: Vec<(Phase, Phase)>,
    /// Crisis-began events emitted.
    crisis_began: usize,
    phase_after: Phase,
}

/// The events chain from the phase before to the phase after, each link
/// strictly forward, and crisis is announced once for each time it is
/// entered.
fn phase_obeys(t: &PhaseTrans) -> bool {
    let mut at = t.phase_before;
    for (from, to) in &t.links {
        if *from != at || phase_rank(*to) <= phase_rank(*from) {
            return false;
        }
        at = *to;
    }
    let enters = t
        .links
        .iter()
        .filter(|(_, to)| *to == Phase::Crisis)
        .count();
    at == t.phase_after && t.crisis_began == enters
}

/// Ui owns the pause rule and Ai the phase rule.
fn broken_by_command(p: &PauseTrans, q: &PhaseTrans) -> Vec<Aspect> {
    let mut broken = Vec::new();
    if !phase_obeys(q) {
        broken.push(Aspect::Ai);
    }
    if !pause_obeys(p) {
        broken.push(Aspect::Ui);
    }
    broken
}

/// The last pause command among those issued in one tick.
fn last_pause(cmds: &[Command]) -> Option<bool> {
    cmds.iter().rev().find_map(|c| match c {
        Command::Pause { on } => Some(*on),
        _ => None,
    })
}

#[test]
fn command_rules_match_the_idris_fixtures() {
    use Phase::{Crisis, Quiet, Result};
    let pause = |paused_before, command, paused_after| PauseTrans {
        paused_before,
        command,
        paused_after,
    };
    let phase = |phase_before, links: &[(Phase, Phase)], crisis_began, phase_after| PhaseTrans {
        phase_before,
        links: links.to_vec(),
        crisis_began,
        phase_after,
    };
    let running = pause(false, None, false);
    let quiet = phase(Quiet, &[], 0, Quiet);
    let ui: &[Aspect] = &[Aspect::Ui];
    let ai: &[Aspect] = &[Aspect::Ai];
    #[rustfmt::skip]
    let fixtures: [(&str, PauseTrans, PhaseTrans, &[Aspect]); 18] = [
        ("nothingHappenedHolds", running, quiet.clone(), &[]),
        ("pauseHolds", pause(false, Some(true), true), quiet.clone(), &[]),
        ("resumeHolds", pause(true, Some(false), false), quiet.clone(), &[]),
        ("staysPausedHolds", pause(true, None, true), quiet.clone(), &[]),
        ("cannotResumeIsUi", pause(true, Some(false), true), quiet.clone(), ui),
        ("pauseIgnoredIsUi", pause(false, Some(true), false), quiet.clone(), ui),
        ("pauseLostIsUi", pause(true, None, false), quiet.clone(), ui),
        ("pausedUnaskedIsUi", pause(false, None, true), quiet.clone(), ui),
        ("crisisHolds", running, phase(Quiet, &[(Quiet, Crisis)], 1, Crisis), &[]),
        ("endHolds", running, phase(Crisis, &[(Crisis, Result)], 0, Result), &[]),
        ("crisisThenEndHolds", running, phase(Quiet, &[(Quiet, Crisis), (Crisis, Result)], 1, Result), &[]),
        ("crisisAgainIsAi", running, phase(Crisis, &[(Crisis, Crisis)], 1, Crisis), ai),
        ("silentChangeIsAi", running, phase(Quiet, &[], 0, Crisis), ai),
        ("announcedNotDoneIsAi", running, phase(Crisis, &[(Crisis, Result)], 0, Crisis), ai),
        ("unannouncedCrisisIsAi", running, phase(Quiet, &[(Quiet, Crisis)], 0, Crisis), ai),
        ("wrongStartIsAi", running, phase(Crisis, &[(Quiet, Crisis)], 1, Crisis), ai),
        ("backwardsIsAi", running, phase(Result, &[(Result, Crisis)], 1, Crisis), ai),
        ("bothBrokenNamesBoth", pause(true, None, false), phase(Quiet, &[], 0, Crisis), &[Aspect::Ai, Aspect::Ui]),
    ];
    for (name, p, q, owners) in fixtures {
        assert_eq!(broken_by_command(&p, &q), owners, "fixture {name}");
    }
}

/// The command rules must be able to fail on a real run, and must name the
/// owner: a run paused through the snapshot seam, with no pause command,
/// is charged to Ui.
#[test]
fn a_pause_nobody_asked_for_names_its_owner() {
    let mut r = Runner::standard();
    r.step(&[]);
    let mut watch = MeterWatch::start(&r);
    let mut snap = r.sim.snapshot();
    snap.paused = true;
    let def = snap.definition.clone();
    let Ok(restored) = GhostLobbySim::restore(def, snap) else {
        panic!("the snapshot seam refused the edit: this control no longer reaches the rule");
    };
    r.sim = restored;
    let (pause, phase) = watch.observe_command(&r, None);
    assert_eq!(broken_by_command(&pause, &phase), [Aspect::Ui]);
}

// --- Ownership inventory ---------------------------------------------------
// docs/verification/zigzag-ownership.tsv has one row for every field of a
// snapshot and every kind of event, saying which aspect owns an invariant
// over it and how strong that invariant is. Most rows say "none". The test
// below keeps the list complete: a new field or event kind with no row
// fails it, so what the harness does not check stays written down.

const OWNERSHIP: &str = include_str!("../../../docs/verification/zigzag-ownership.tsv");

/// Names declared in the body that follows `header` in Rust source: `pub`
/// fields of a struct, or the variants of an enum.
fn declared(source: &str, header: &str) -> Vec<String> {
    source
        .lines()
        .skip_while(|l| *l != header)
        .skip(1)
        .take_while(|l| *l != "}")
        .filter_map(|l| {
            let l = l.strip_prefix("    ")?;
            let l = l.strip_prefix("pub ").unwrap_or(l);
            let first = l.chars().next()?;
            if !(first.is_ascii_alphabetic()) {
                return None;
            }
            let name: String = l
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            let rest = &l[name.len()..];
            let is_item = rest.starts_with(':')
                || rest.starts_with(" {")
                || rest.starts_with('(')
                || rest.starts_with(',');
            is_item.then_some(name)
        })
        .collect()
}

/// What an inventory lacks, and what it lists that does not exist.
fn inventory_gaps(inventory: &str, wanted: &[(&str, Vec<String>)]) -> Vec<String> {
    const STRENGTHS: [&str; 5] = ["exact", "bounded", "range", "read", "none"];
    const OWNERS: [&str; 7] = ["Security", "Network", "Sim", "Ai", "Persistence", "Ui", "-"];
    let mut gaps = Vec::new();
    let mut rows: BTreeSet<(String, String)> = BTreeSet::new();
    for line in inventory
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() != 5 || !STRENGTHS.contains(&cols[2]) || !OWNERS.contains(&cols[3]) {
            gaps.push(format!("malformed row: {line}"));
            continue;
        }
        if (cols[2] == "none" || cols[2] == "read") != (cols[3] == "-") {
            gaps.push(format!("owner and strength disagree: {line}"));
        }
        if !rows.insert((cols[0].to_owned(), cols[1].to_owned())) {
            gaps.push(format!("listed twice: {} {}", cols[0], cols[1]));
        }
    }
    for (kind, names) in wanted {
        for name in names {
            if !rows.remove(&((*kind).to_owned(), name.clone())) {
                gaps.push(format!("no row for {kind} {name}"));
            }
        }
    }
    gaps.extend(
        rows.into_iter()
            .map(|(k, n)| format!("row for {k} {n}, which does not exist")),
    );
    gaps
}

fn everything_a_run_holds() -> Vec<(&'static str, Vec<String>)> {
    let mut snapshot = declared(
        include_str!("../src/scenario/snapshot.rs"),
        "pub struct RuntimeSnapshot {",
    );
    snapshot.retain(|f| f != "state");
    vec![
        ("snapshot", snapshot),
        (
            "state",
            declared(
                include_str!("../src/scenario/state.rs"),
                "pub struct RuntimeState {",
            ),
        ),
        (
            "event",
            declared(include_str!("../src/scenario/event.rs"), "pub enum Event {"),
        ),
    ]
}

#[test]
fn the_ownership_inventory_is_complete() {
    let wanted = everything_a_run_holds();
    // The reader found something to check: an empty list would pass anything.
    for (kind, names) in &wanted {
        assert!(names.len() >= 5, "found only {} {kind} names", names.len());
    }
    let gaps = inventory_gaps(OWNERSHIP, &wanted);
    assert!(gaps.is_empty(), "ownership inventory: {gaps:#?}");
}

/// The completeness check must be able to fail: a field with no row, a row
/// for nothing, a repeated row and a bad strength are each reported.
#[test]
fn an_incomplete_inventory_is_reported() {
    let wanted = vec![("state", vec!["alert".to_owned(), "doors".to_owned()])];
    let inventory = "# comment\n\
        state\talert\tbounded\tSecurity\tnote\n\
        state\talert\tbounded\tSecurity\tnote\n\
        state\tghost\tnone\t-\t\n\
        state\tbadge\tsometimes\t-\t\n\
        state\tlamp\tnone\tUi\t\n";
    let gaps = inventory_gaps(inventory, &wanted);
    for want in [
        "no row for state doors",
        "row for state ghost, which does not exist",
        "listed twice: state alert",
        "malformed row: state\tbadge\tsometimes\t-\t",
        "owner and strength disagree: state\tlamp\tnone\tUi\t",
    ] {
        assert!(
            gaps.iter().any(|g| g == want),
            "missing {want:?} in {gaps:#?}"
        );
    }
}

// --- Bodies, and a frozen clock --------------------------------------------
// What one tick may do to the player's body and the guard's, and what a
// tick may do when the clock stands still. Mirrors `BodyTrans` and
// `brokenByBody` in the Idris model; `body_rules_match_the_idris_fixtures`
// checks the two agree.

/// One tick, as the body rules read it.
#[derive(Debug, Clone)]
struct BodyTrans {
    clock_moved: bool,
    /// The whole state is the same after the tick as before.
    state_same: bool,
    /// Paused before the tick, paused after it, and no resume was issued.
    stays_paused: bool,
    /// The clock stood still and the run was not paused: a snapshot step.
    snap_step: bool,
    /// The player is on the floor before and after.
    on_floor: bool,
    /// Player's feet after the tick, and the floor line (y grows downward).
    feet: f64,
    floor_line: f64,
    grounded: bool,
    vy: f64,
    /// The player's centre changed sides of a door closed before and after.
    player_crossed: bool,
    /// The same for the guard.
    guard_crossed: bool,
    /// The guard's state-change events, as (from, to), in order.
    mode_links: Vec<(BillyMode, BillyMode)>,
    mode_before: BillyMode,
    mode_after: BillyMode,
    speed_before: f64,
    speed_after: f64,
    vx_after: f64,
    facing: f64,
    /// The guard is in a lift.
    riding: bool,
}

fn frozen_frame(t: &BodyTrans) -> bool {
    t.clock_moved || t.state_same
}

fn paused_still(t: &BodyTrans) -> bool {
    !(t.stays_paused && t.clock_moved)
}

fn ground_holds(t: &BodyTrans) -> bool {
    !t.on_floor
        || (t.feet <= t.floor_line + EPS
            && (!t.grounded || ((t.feet - t.floor_line).abs() <= EPS && t.vy.abs() <= EPS)))
}

fn mode_obeys(t: &BodyTrans) -> bool {
    let mut at = t.mode_before;
    for (from, to) in &t.mode_links {
        if *from != at || to == from {
            return false;
        }
        at = *to;
    }
    at == t.mode_after
}

fn heading_holds(t: &BodyTrans) -> bool {
    t.riding || t.speed_after <= t.speed_before + EPS || t.vx_after * t.facing > 0.0
}

/// Sim owns the player's body, Ai the guard's, Persistence a snapshot step
/// that changed something, Ui a paused tick that did.
fn broken_by_body(t: &BodyTrans) -> Vec<Aspect> {
    let mut broken = Vec::new();
    if !(ground_holds(t) && !t.player_crossed) {
        broken.push(Aspect::Sim);
    }
    if !(mode_obeys(t) && heading_holds(t) && !t.guard_crossed) {
        broken.push(Aspect::Ai);
    }
    if !(frozen_frame(t) || !t.snap_step) {
        broken.push(Aspect::Persistence);
    }
    if !(paused_still(t) && (frozen_frame(t) || t.snap_step)) {
        broken.push(Aspect::Ui);
    }
    broken
}

/// What the body rules remember from the tick before.
struct BodyBefore {
    state: String,
    on_floor: bool,
    player_centre: f64,
    guard_centre: f64,
    guard_riding: bool,
    mode: BillyMode,
    speed: f64,
    /// Each door's plane and whether it is closed.
    doors: Vec<(f64, bool)>,
}

impl BodyBefore {
    fn of(r: &Runner) -> Self {
        let s = r.sim.state();
        let def = r.sim.definition();
        BodyBefore {
            state: serde_json::to_string(s).unwrap(),
            on_floor: s.player.place == Place::Floor,
            player_centre: s.player.x + def.player.w / 2.0,
            guard_centre: s.billy.x + def.billy.w / 2.0,
            guard_riding: s.billy.riding.is_some(),
            mode: s.billy.mode,
            speed: s.billy.vx.abs(),
            doors: s
                .doors
                .iter()
                .map(|d| (d.x, !(d.open > 0.0 || d.unlocked)))
                .collect(),
        }
    }
}

/// Whether a centre changed sides of a door that was closed before and is
/// closed after.
fn crossed_a_closed_door(
    before: &[(f64, bool)],
    after: &[(f64, bool)],
    from: f64,
    to: f64,
) -> bool {
    before
        .iter()
        .zip(after)
        .any(|((x, was_closed), (_, is_closed))| {
            *was_closed && *is_closed && ((from < *x && to >= *x) || (from > *x && to <= *x))
        })
}

fn walking() -> BodyTrans {
    BodyTrans {
        clock_moved: true,
        state_same: false,
        stays_paused: false,
        snap_step: false,
        on_floor: true,
        feet: 100.0,
        floor_line: 100.0,
        grounded: true,
        vy: 0.0,
        player_crossed: false,
        guard_crossed: false,
        mode_links: Vec::new(),
        mode_before: BillyMode::Guard,
        mode_after: BillyMode::Guard,
        speed_before: 1.0,
        speed_after: 1.5,
        vx_after: 1.5,
        facing: 1.0,
        riding: false,
    }
}

#[test]
fn body_rules_match_the_idris_fixtures() {
    use BillyMode::{Assess, Guard, Pursue};
    let w = walking();
    let sim: &[Aspect] = &[Aspect::Sim];
    let ai: &[Aspect] = &[Aspect::Ai];
    let ui: &[Aspect] = &[Aspect::Ui];
    #[rustfmt::skip]
    let fixtures: [(&str, BodyTrans, &[Aspect]); 17] = [
        ("walkingHolds", w.clone(), &[]),
        ("midJumpHolds", BodyTrans { feet: 80.0, grounded: false, vy: -3.0, ..w.clone() }, &[]),
        ("modeChangeHolds", BodyTrans { mode_links: vec![(Guard, Assess), (Assess, Pursue)], mode_after: Pursue, ..w.clone() }, &[]),
        ("slowingHolds", BodyTrans { speed_after: 0.5, vx_after: -0.5, ..w.clone() }, &[]),
        ("pausedTickHolds", BodyTrans { clock_moved: false, state_same: true, stays_paused: true, ..w.clone() }, &[]),
        ("offFloorIsUnchecked", BodyTrans { on_floor: false, feet: 500.0, ..w.clone() }, &[]),
        ("sunkIsSim", BodyTrans { feet: 120.0, ..w.clone() }, sim),
        ("groundedInAirIsSim", BodyTrans { feet: 80.0, vy: -3.0, ..w.clone() }, sim),
        ("playerThroughDoorIsSim", BodyTrans { player_crossed: true, ..w.clone() }, sim),
        ("guardThroughDoorIsAi", BodyTrans { guard_crossed: true, ..w.clone() }, ai),
        ("modeToItselfIsAi", BodyTrans { mode_links: vec![(Guard, Guard)], ..w.clone() }, ai),
        ("silentModeChangeIsAi", BodyTrans { mode_after: Pursue, ..w.clone() }, ai),
        ("backwardsIsAiToo", BodyTrans { facing: -1.0, ..w.clone() }, ai),
        ("ridingIsUnchecked", BodyTrans { facing: -1.0, riding: true, ..w.clone() }, &[]),
        ("pausedButMovedIsUi", BodyTrans { stays_paused: true, ..w.clone() }, ui),
        ("frozenButChangedIsUi", BodyTrans { clock_moved: false, ..w.clone() }, ui),
        ("snapChangedIsPersistence", BodyTrans { clock_moved: false, snap_step: true, ..w.clone() }, &[Aspect::Persistence]),
    ];
    for (name, t, owners) in fixtures {
        assert_eq!(broken_by_body(&t), owners, "fixture {name}");
    }
}

/// The body rules must be able to fail on a real run, and must name the
/// owner: a player put below the floor through the snapshot seam is charged
/// to Sim on the next tick, and the change made while the clock stood still
/// is charged to Persistence.
#[test]
fn a_sunken_player_names_its_owner() {
    let mut r = Runner::standard();
    r.step(&[]);
    let mut watch = MeterWatch::start(&r);
    let mut snap = r.sim.snapshot();
    snap.state.player.y += 40.0;
    snap.state.player.grounded = false;
    snap.state.player.vy = -50.0;
    let def = snap.definition.clone();
    let Ok(restored) = GhostLobbySim::restore(def, snap) else {
        panic!("the snapshot seam refused the edit: this control no longer reaches the rule");
    };
    r.sim = restored;
    let t = watch.observe_body(&r, None);
    assert_eq!(broken_by_body(&t), [Aspect::Sim, Aspect::Persistence]);
}

/// A second long run, which moves: a pivot, then right held, a jump every 40
/// ticks and an interact every 55, until the run ends. A reach test for the
/// body rules: the player must leave the ground and the guard must change
/// mode, and no rule of any kind may fail on the way.
#[test]
fn every_rule_holds_on_a_long_walk() {
    let mut r = Runner::standard();
    r.step(&[Command::Pivot {
        target: PivotTarget::Bridge,
    }]);
    let mut watch = MeterWatch::start(&r);
    let mut last_phase = 0u8;
    let mut airborne = 0;
    for tick in 0..6000u32 {
        if r.sim.is_ended() {
            break;
        }
        let mut cmds = vec![Command::SetButton {
            button: Button::Right,
            down: true,
        }];
        if tick % 40 == 0 {
            cmds.push(Command::Jump);
        }
        if tick % 55 == 0 {
            cmds.push(Command::Interact);
        }
        r.step(&cmds);
        assert_invariants(&r, &mut last_phase);
        watch.check_tick(&r, &cmds);
        if !r.sim.state().player.grounded {
            airborne += 1;
        }
    }
    let mode_changes = r.count(|e| matches!(e, Event::BillyStateChanged { .. }));
    assert!(
        airborne >= 10,
        "the player left the ground: {airborne} ticks"
    );
    assert!(mode_changes >= 2, "the guard changed mode: {mode_changes}");
}

// --- Tick-sized actions and trace classes --------------------------------
// The routes above move in whole 30-tick steps, so two aspects' actions
// never overlap in time: a snapshot is never taken while the run is paused.
// Here an action is one tick (or one snapshot), and every sequence of
// TRACE_DEPTH actions is explored, so such overlaps are reached.
//
// Two actions are independent when their declared footprints are disjoint;
// one sequence per class of sequences equal up to swapping adjacent
// independent actions is explored. The footprints declared here are read
// AND write sets, which is what makes that reduction sound. With them
// every pair is dependent (see `declared_footprints_leave_no_pair_independent`),
// so nothing is skipped: the declaration is recorded so that a later, finer
// one has something to be checked against.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Act {
    Pause,
    Resume,
    Snap,
    Camera,
    Pivot,
    Move,
    Crisis,
}

const ACTS: [Act; 7] = [
    Act::Pause,
    Act::Resume,
    Act::Snap,
    Act::Camera,
    Act::Pivot,
    Act::Move,
    Act::Crisis,
];

const TRACE_DEPTH: usize = 4;

/// The whole state: the footprint of an action that reads all of it.
const WHOLE_STATE: &str = "*";

/// Declared footprint of an action: the top-level state fields it may read
/// or write. Every ticking action reads and writes the clock; a snapshot
/// reads everything.
fn footprint(a: Act) -> &'static [&'static str] {
    match a {
        Act::Pause | Act::Resume => &["paused", "t"],
        Act::Snap => &[WHOLE_STATE],
        Act::Camera => &["t", "actions", "alert", "bandwidth", "stats"],
        Act::Pivot => &["t", "agents", "stats"],
        Act::Move => &["t", "player", "billy"],
        Act::Crisis => &["t", "phase", "alert", "billy"],
    }
}

fn independent(a: Act, b: Act) -> bool {
    let (fa, fb) = (footprint(a), footprint(b));
    if fa.contains(&WHOLE_STATE) || fb.contains(&WHOLE_STATE) {
        return false;
    }
    !fa.iter().any(|f| fb.contains(f))
}

/// Whether a sequence is the one explored for its class: the least in
/// dictionary order. It is not least exactly when some later action is
/// smaller than an earlier one and independent of everything between.
fn is_class_representative(seq: &[Act]) -> bool {
    for i in 0..seq.len() {
        for j in (i + 1)..seq.len() {
            if seq[j] < seq[i] && seq[i..j].iter().all(|x| independent(*x, seq[j])) {
                return false;
            }
        }
    }
    true
}

/// Apply one action, then check every aspect-owned invariant. While the
/// harness has paused the run and not resumed it, the clock must not move:
/// that invariant is owned by Ui.
fn apply_act(
    r: &mut Runner,
    last_phase: &mut u8,
    paused: &mut bool,
    watch: &mut MeterWatch,
    a: Act,
) {
    let before = r.sim.state().t;
    let cmds: Vec<Command> = match a {
        Act::Pause => vec![Command::Pause { on: true }],
        Act::Resume => vec![Command::Pause { on: false }],
        Act::Snap => vec![],
        Act::Camera => vec![Command::Uplink {
            kind: ActionKind::Camera,
        }],
        Act::Pivot => vec![Command::Pivot {
            target: PivotTarget::Bridge,
        }],
        Act::Move => vec![Command::SetButton {
            button: Button::Right,
            down: true,
        }],
        Act::Crisis => vec![Command::ForceCrisis],
    };
    match a {
        Act::Pause => *paused = true,
        Act::Resume => *paused = false,
        _ => {}
    }
    if a == Act::Snap {
        let snap = r.sim.snapshot();
        let def = snap.definition.clone();
        r.sim = GhostLobbySim::restore(def, snap).expect("snapshot restores");
    } else {
        r.step(&cmds);
    }
    assert_invariants(r, last_phase);
    watch.check_tick(r, &cmds);
    if *paused {
        assert_eq!(
            r.sim.state().t,
            before,
            "invariant broken, owned by [Ui]: the clock moved while the run was paused"
        );
    }
}

fn run_acts(seq: &[Act]) -> Runner {
    let mut r = Runner::standard();
    let (mut last_phase, mut paused) = (0u8, false);
    let mut watch = MeterWatch::start(&r);
    for a in seq {
        apply_act(&mut r, &mut last_phase, &mut paused, &mut watch, *a);
    }
    r
}

/// Every sequence of TRACE_DEPTH actions, in dictionary order.
fn all_act_sequences() -> Vec<Vec<Act>> {
    let mut seqs: Vec<Vec<Act>> = vec![Vec::new()];
    for _ in 0..TRACE_DEPTH {
        seqs = seqs
            .into_iter()
            .flat_map(|s| {
                ACTS.iter().map(move |a| {
                    let mut t = s.clone();
                    t.push(*a);
                    t
                })
            })
            .collect();
    }
    seqs
}

#[test]
fn declared_footprints_leave_no_pair_independent() {
    // Recorded as a finding, and as a guard: a finer declaration that makes
    // some pair independent must come with a check that the pair commutes.
    let independent_pairs = ACTS
        .iter()
        .flat_map(|a| ACTS.iter().map(move |b| (*a, *b)))
        .filter(|(a, b)| a < b && independent(*a, *b))
        .count();
    assert_eq!(independent_pairs, 0);
}

#[test]
fn invariants_hold_on_every_trace_class_to_the_depth_explored() {
    let all = all_act_sequences();
    assert_eq!(all.len(), ACTS.len().pow(TRACE_DEPTH as u32));
    let mut explored = 0;
    let mut snapshot_while_paused = 0;
    for seq in all.iter().filter(|s| is_class_representative(s)) {
        // apply_act panics, naming the owner, if an invariant breaks.
        let _ = run_acts(seq);
        explored += 1;
        let mut paused = false;
        for a in seq {
            match a {
                Act::Pause => paused = true,
                Act::Resume => paused = false,
                Act::Snap if paused => {
                    snapshot_while_paused += 1;
                    break;
                }
                _ => {}
            }
        }
    }
    // With every pair dependent, each sequence is its own class.
    assert_eq!(explored, all.len());
    // The overlap whole-step routes cannot produce is reached here.
    assert!(
        snapshot_while_paused > 0,
        "no explored sequence snapshots a paused run"
    );
}

// ---- Events -----------------------------------------------------------------
// Rules on what one tick may report, mirrored from the Idris model
// (`brokenByEvents`). The earlier rules read events to classify a tick; these
// hold the events themselves to the commands given and to the state before
// and after. A tick that restarts the run is held only to the first rule.

type Ledger = (ObjectiveStatus, ObjectiveStatus, ObjectiveStatus);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Deny {
    OnCooldown,
    NoBandwidth,
    VacuumFallen,
    NoRoute,
}

/// One tick, as the event rules read it. Field for field the Idris
/// `EventTrans`.
#[derive(Debug, Clone, PartialEq)]
struct EventTrans {
    restart: bool,
    opens_run: bool,
    start_in_order: bool,
    start_seed: u32,
    announced_seed: u32,
    run_seed: u32,
    start_config: bool,
    start_outside: bool,
    has_exterior: bool,
    paused_before: bool,
    paused_after: bool,
    pause_events: Vec<bool>,
    other_events: usize,
    noticed: Vec<u64>,
    hacker_inputs: Vec<u64>,
    uplink_tick: bool,
    commanded: usize,
    named: Vec<usize>,
    acted: usize,
    denials: Vec<Deny>,
    cd_before: f64,
    bw_before: f64,
    cost: f64,
    vacuum_kind: bool,
    last_hops: Option<u32>,
    hops_after: u32,
    ledger_same: bool,
    updates: usize,
    last_is_ledger: bool,
    ended_before: bool,
    ended_after: bool,
    run_ended: usize,
    to_result: usize,
    alarms_flip: bool,
    alarms_agree: bool,
    began_reasons: Vec<CrisisReason>,
    phase_reasons: Vec<CrisisReason>,
    usb_taken: bool,
    forced: bool,
    quiet_remaining: f64,
}

fn start_obeys(t: &EventTrans) -> bool {
    !t.opens_run
        || (t.start_in_order
            && t.start_seed == t.run_seed
            && t.announced_seed == t.run_seed
            && t.start_config
            && t.start_outside == t.has_exterior)
}

fn paused_answers(t: &EventTrans) -> bool {
    !t.paused_after || (t.other_events == 0 && t.noticed == t.hacker_inputs)
}

fn pause_chains(t: &EventTrans) -> bool {
    let mut now = t.paused_before;
    for to in &t.pause_events {
        if now == *to {
            return false;
        }
        now = *to;
    }
    now == t.paused_after
}

fn gate_open(t: &EventTrans) -> bool {
    t.cd_before <= 0.0 && t.bw_before >= t.cost
}

fn denial_fits(t: &EventTrans, d: Deny) -> bool {
    match d {
        Deny::OnCooldown => t.cd_before > 0.0,
        Deny::NoBandwidth => t.cd_before <= 0.0 && t.bw_before < t.cost,
        Deny::NoRoute => gate_open(t),
        Deny::VacuumFallen => t.vacuum_kind && t.acted >= 1,
    }
}

fn denial_obeys(t: &EventTrans) -> bool {
    !t.uplink_tick
        || (t.named.iter().all(|k| *k == t.commanded)
            && (t.acted == 0 || gate_open(t))
            && t.denials.iter().all(|d| denial_fits(t, *d)))
}

fn hops_obey(t: &EventTrans) -> bool {
    t.last_hops.is_none_or(|h| h == t.hops_after)
}

fn ledger_obeys(t: &EventTrans) -> bool {
    if t.ledger_same {
        t.updates == 0
    } else {
        t.updates >= 1 && t.last_is_ledger
    }
}

fn end_obeys(t: &EventTrans) -> bool {
    let announced = if !t.ended_before && t.ended_after {
        t.run_ended == 1 && t.to_result == 1
    } else {
        t.run_ended == 0 && t.to_result == 0
    };
    announced && (!t.ended_before || t.other_events == 0)
}

fn alarm_obeys(t: &EventTrans) -> bool {
    t.alarms_flip && t.alarms_agree
}

fn cause_fits(t: &EventTrans, reason: CrisisReason) -> bool {
    match reason {
        CrisisReason::Usb => t.usb_taken,
        CrisisReason::Test => t.forced,
        CrisisReason::Timer => !t.usb_taken && !t.forced && t.quiet_remaining <= 0.0,
    }
}

fn cause_obeys(t: &EventTrans) -> bool {
    t.began_reasons == t.phase_reasons && t.began_reasons.iter().all(|r| cause_fits(t, *r))
}

fn broken_by_events(t: &EventTrans) -> Vec<Aspect> {
    let live = !t.restart;
    let mut broken = Vec::new();
    if live && !alarm_obeys(t) {
        broken.push(Aspect::Security);
    }
    if live && !(denial_obeys(t) && hops_obey(t)) {
        broken.push(Aspect::Network);
    }
    if live && !(ledger_obeys(t) && cause_obeys(t)) {
        broken.push(Aspect::Ai);
    }
    if !start_obeys(t) {
        broken.push(Aspect::Persistence);
    }
    if live && !(paused_answers(t) && pause_chains(t) && end_obeys(t)) {
        broken.push(Aspect::Ui);
    }
    broken
}

/// A command as a number, for comparing the commands a paused run was given
/// with the ones it says it refused.
fn command_code(c: &Command) -> u64 {
    format!("{c:?}")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

fn kind_index(kind: ActionKind) -> usize {
    ActionKind::ALL
        .iter()
        .position(|k| *k == kind)
        .expect("every kind is listed")
}

fn alarms_sounding(r: &Runner) -> BTreeSet<String> {
    r.sim
        .state()
        .infra
        .as_ref()
        .map(|i| {
            i.alarms
                .iter()
                .filter(|(_, on)| **on)
                .map(|(id, _)| id.clone())
                .collect()
        })
        .unwrap_or_default()
}

impl MeterWatch {
    /// The tick since the last call, as the event rules read it. Call before
    /// the other observers, which move the cursors on.
    fn observe_events(&mut self, r: &Runner, cmds: &[Command]) -> EventTrans {
        let s = r.sim.state();
        let def = r.sim.definition();
        let events = &r.log[self.log_len..];
        let restart = cmds.iter().any(|c| matches!(c, Command::Restart));

        // E1: the events that open a run. The first time through, the run's
        // own first two; in a restart tick, the two after `Restarted`.
        let opening: Option<&[Event]> = if restart {
            events
                .iter()
                .position(|e| matches!(e, Event::Restarted { .. }))
                .map(|i| &events[i + 1..])
        } else if !self.opened {
            Some(&r.log[..])
        } else {
            None
        };
        self.opened = true;
        let (mut start_in_order, mut start_seed, mut announced_seed) = (false, 0, 0);
        let (mut start_config, mut start_outside) = (false, false);
        if let Some(
            [
                Event::RunStarted {
                    seed,
                    difficulty,
                    reduced_motion,
                    outside,
                },
                Event::SeedAnnounced { seed: announced },
                ..,
            ],
        ) = opening
        {
            let cfg = r.sim.config();
            start_in_order = true;
            start_seed = *seed;
            announced_seed = *announced;
            start_config = *difficulty == cfg.difficulty && *reduced_motion == cfg.reduced_motion;
            start_outside = *outside;
        }

        let uplink = match cmds {
            [Command::Uplink { kind }] if !self.paused && !self.ended => Some(*kind),
            _ => None,
        };
        let commanded = uplink.map(kind_index).unwrap_or(0);
        let mut named = Vec::new();
        let mut acted = 0;
        let mut denials = Vec::new();
        let mut pause_events = Vec::new();
        let mut other_events = 0;
        let mut noticed = Vec::new();
        let mut last_hops = None;
        let mut updates = 0;
        let mut last_is_ledger = false;
        let (mut run_ended, mut to_result) = (0, 0);
        let mut sounding = self.sounding.clone();
        let mut alarms_flip = true;
        let (mut began_reasons, mut phase_reasons) = (Vec::new(), Vec::new());
        let mut usb_taken = false;
        for e in events {
            if !matches!(
                e,
                Event::Paused | Event::Resumed | Event::HackerInputPaused { .. }
            ) {
                other_events += 1;
            }
            match e {
                Event::Paused => pause_events.push(true),
                Event::Resumed => pause_events.push(false),
                Event::HackerInputPaused { command } => noticed.push(command_code(command)),
                Event::UplinkAction { kind } => {
                    named.push(kind_index(*kind));
                    acted += 1;
                }
                Event::UplinkDenied { kind, reason } => {
                    named.push(kind_index(*kind));
                    denials.push(match reason {
                        DenyReason::Cooldown => Deny::OnCooldown,
                        DenyReason::Bandwidth => Deny::NoBandwidth,
                        DenyReason::VacuumFallen => Deny::VacuumFallen,
                        DenyReason::NoRoute => Deny::NoRoute,
                    });
                }
                Event::PivotOpened { hops, .. } | Event::PivotClosed { hops } => {
                    last_hops = Some(*hops);
                }
                Event::ObjectivesUpdated {
                    note,
                    misdirect,
                    exit,
                } => {
                    updates += 1;
                    last_is_ledger = (*note, *misdirect, *exit) == s.objective_ledger;
                }
                Event::RunEnded { .. } => run_ended += 1,
                Event::PhaseChanged { to, reason, .. } => match to {
                    Phase::Result => to_result += 1,
                    Phase::Crisis => {
                        // A link into crisis with no reason cannot agree with
                        // any `CrisisBegan`: leave the lists unequal.
                        if let Some(reason) = reason {
                            phase_reasons.push(*reason);
                        } else {
                            began_reasons.push(CrisisReason::Timer);
                            began_reasons.push(CrisisReason::Timer);
                        }
                    }
                    Phase::Quiet => {}
                },
                Event::CrisisBegan { reason } => began_reasons.push(*reason),
                Event::UsbTaken { .. } => usb_taken = true,
                Event::AlarmChanged {
                    alarm,
                    sounding: on,
                    ..
                } => {
                    if sounding.contains(alarm) == *on {
                        alarms_flip = false;
                    }
                    if *on {
                        sounding.insert(alarm.clone());
                    } else {
                        sounding.remove(alarm);
                    }
                }
                _ => {}
            }
        }
        let t = EventTrans {
            restart,
            opens_run: opening.is_some(),
            start_in_order,
            start_seed,
            announced_seed,
            run_seed: r.sim.seed(),
            start_config,
            start_outside,
            has_exterior: def.exterior.is_some(),
            paused_before: self.paused,
            paused_after: r.sim.is_paused(),
            pause_events,
            other_events,
            noticed,
            hacker_inputs: cmds
                .iter()
                .filter(|c| c.hacker_input_name().is_some())
                .map(command_code)
                .collect(),
            uplink_tick: uplink.is_some(),
            commanded,
            named,
            acted,
            denials,
            cd_before: self.cds[commanded],
            bw_before: self.bandwidth,
            cost: uplink
                .and_then(|k| def.actions.get(&k))
                .map(|a| a.cost)
                .unwrap_or(0.0),
            vacuum_kind: uplink == Some(ActionKind::Vacuum),
            last_hops,
            hops_after: s.agents.hacker.hops(),
            ledger_same: self.ledger == s.objective_ledger,
            updates,
            last_is_ledger,
            ended_before: self.ended,
            ended_after: r.sim.is_ended(),
            run_ended,
            to_result,
            alarms_flip,
            alarms_agree: sounding == alarms_sounding(r),
            began_reasons,
            phase_reasons,
            usb_taken,
            forced: cmds.iter().any(|c| matches!(c, Command::ForceCrisis)),
            quiet_remaining: s.quiet_remaining,
        };
        self.ended = t.ended_after;
        self.ledger = s.objective_ledger;
        t
    }
}

fn silent() -> EventTrans {
    EventTrans {
        restart: false,
        opens_run: false,
        start_in_order: false,
        start_seed: 0,
        announced_seed: 0,
        run_seed: 0,
        start_config: false,
        start_outside: false,
        has_exterior: false,
        paused_before: false,
        paused_after: false,
        pause_events: vec![],
        other_events: 0,
        noticed: vec![],
        hacker_inputs: vec![],
        uplink_tick: false,
        commanded: 0,
        named: vec![],
        acted: 0,
        denials: vec![],
        cd_before: 0.0,
        bw_before: 0.0,
        cost: 0.0,
        vacuum_kind: false,
        last_hops: None,
        hops_after: 0,
        ledger_same: true,
        updates: 0,
        last_is_ledger: false,
        ended_before: false,
        ended_after: false,
        run_ended: 0,
        to_result: 0,
        alarms_flip: true,
        alarms_agree: true,
        began_reasons: vec![],
        phase_reasons: vec![],
        usb_taken: false,
        forced: false,
        quiet_remaining: 5.0,
    }
}

/// The Idris fixtures, row for row (`silentHolds` to `twoBrokenNamesBoth`).
#[test]
fn event_rules_match_the_idris_fixtures() {
    use CrisisReason::{Test, Timer, Usb};
    let s = silent();
    let start = EventTrans {
        opens_run: true,
        start_in_order: true,
        start_seed: 7,
        announced_seed: 7,
        run_seed: 7,
        start_config: true,
        other_events: 2,
        ..s.clone()
    };
    let paused = EventTrans {
        paused_before: true,
        paused_after: true,
        ..s.clone()
    };
    let uplink = EventTrans {
        uplink_tick: true,
        commanded: 2,
        named: vec![2],
        bw_before: 30.0,
        cost: 20.0,
        other_events: 1,
        ..s.clone()
    };
    let crisis = EventTrans {
        other_events: 3,
        ..s.clone()
    };
    let security: &[Aspect] = &[Aspect::Security];
    let network: &[Aspect] = &[Aspect::Network];
    let ai: &[Aspect] = &[Aspect::Ai];
    let persistence: &[Aspect] = &[Aspect::Persistence];
    let ui: &[Aspect] = &[Aspect::Ui];
    #[rustfmt::skip]
    let fixtures: [(&str, EventTrans, &[Aspect]); 39] = [
        ("silentHolds", s.clone(), &[]),
        ("startHolds", start.clone(), &[]),
        ("wrongSeedIsPersistence", EventTrans { start_seed: 8, ..start.clone() }, persistence),
        ("wrongOutsideIsPersistence", EventTrans { start_outside: true, ..start.clone() }, persistence),
        ("restartIsHeldToTheStart", EventTrans { restart: true, opens_run: true, other_events: 3, paused_before: true, ..s.clone() }, persistence),
        ("pausedNoticeHolds", EventTrans { noticed: vec![3], hacker_inputs: vec![3], ..paused.clone() }, &[]),
        ("pausingHolds", EventTrans { paused_after: true, pause_events: vec![true], ..s.clone() }, &[]),
        ("missingNoticeIsUi", EventTrans { hacker_inputs: vec![3], ..paused.clone() }, ui),
        ("noticeForNothingIsUi", EventTrans { noticed: vec![9], ..paused.clone() }, ui),
        ("busyWhilePausedIsUi", EventTrans { other_events: 1, ..paused.clone() }, ui),
        ("swappedPauseEventIsUi", EventTrans { paused_after: true, pause_events: vec![false], ..s.clone() }, ui),
        ("silentPauseIsUi", EventTrans { paused_after: true, ..s.clone() }, ui),
        ("uplinkReportHolds", EventTrans { acted: 1, ..uplink.clone() }, &[]),
        ("cooldownDenialHolds", EventTrans { denials: vec![Deny::OnCooldown], cd_before: 1.5, ..uplink.clone() }, &[]),
        ("throttledDenialHolds", EventTrans { uplink_tick: true, commanded: 2, cd_before: 1.5, ..s.clone() }, &[]),
        ("wrongGateIsNetwork", EventTrans { denials: vec![Deny::NoBandwidth], cd_before: 1.5, ..uplink.clone() }, network),
        ("wrongKindIsNetwork", EventTrans { named: vec![1], acted: 1, ..uplink.clone() }, network),
        ("actedThroughAGateIsNetwork", EventTrans { acted: 1, bw_before: 10.0, ..uplink.clone() }, network),
        ("vacuumFallenHolds", EventTrans { commanded: 3, named: vec![3, 3], acted: 1, denials: vec![Deny::VacuumFallen], vacuum_kind: true, other_events: 2, ..uplink.clone() }, &[]),
        ("pivotHolds", EventTrans { last_hops: Some(1), hops_after: 1, other_events: 1, ..s.clone() }, &[]),
        ("wrongHopsIsNetwork", EventTrans { last_hops: Some(0), hops_after: 1, other_events: 1, ..s.clone() }, network),
        ("ledgerChangeHolds", EventTrans { ledger_same: false, updates: 1, last_is_ledger: true, other_events: 1, ..s.clone() }, &[]),
        ("repeatedUpdateIsAi", EventTrans { updates: 1, last_is_ledger: true, other_events: 1, ..s.clone() }, ai),
        ("silentLedgerChangeIsAi", EventTrans { ledger_same: false, ..s.clone() }, ai),
        ("staleUpdateIsAi", EventTrans { ledger_same: false, updates: 1, other_events: 1, ..s.clone() }, ai),
        ("endingHolds", EventTrans { ended_after: true, run_ended: 1, to_result: 1, other_events: 3, ..s.clone() }, &[]),
        ("endedTwiceIsUi", EventTrans { ended_after: true, run_ended: 2, to_result: 1, other_events: 4, ..s.clone() }, ui),
        ("unannouncedEndIsUi", EventTrans { ended_after: true, ..s.clone() }, ui),
        ("noiseAfterTheEndIsUi", EventTrans { ended_before: true, ended_after: true, other_events: 1, ..s.clone() }, ui),
        ("pausedAfterTheEndHolds", EventTrans { ended_before: true, ended_after: true, paused_after: true, pause_events: vec![true], ..s.clone() }, &[]),
        ("alarmNotFlippedIsSecurity", EventTrans { alarms_flip: false, other_events: 1, ..s.clone() }, security),
        ("alarmsDisagreeIsSecurity", EventTrans { alarms_agree: false, ..s.clone() }, security),
        ("timerCrisisHolds", EventTrans { began_reasons: vec![Timer], phase_reasons: vec![Timer], quiet_remaining: 0.0, ..crisis.clone() }, &[]),
        ("usbCrisisHolds", EventTrans { began_reasons: vec![Usb], phase_reasons: vec![Usb], usb_taken: true, other_events: 4, ..s.clone() }, &[]),
        ("forcedCrisisHolds", EventTrans { began_reasons: vec![Test], phase_reasons: vec![Test], forced: true, ..crisis.clone() }, &[]),
        ("wrongCauseIsAi", EventTrans { began_reasons: vec![Usb], phase_reasons: vec![Usb], quiet_remaining: 0.0, ..crisis.clone() }, ai),
        ("earlyTimerIsAi", EventTrans { began_reasons: vec![Timer], phase_reasons: vec![Timer], ..crisis.clone() }, ai),
        ("reasonsDisagreeIsAi", EventTrans { began_reasons: vec![Timer], phase_reasons: vec![Usb], quiet_remaining: 0.0, ..crisis.clone() }, ai),
        ("twoBrokenNamesBoth", EventTrans { last_hops: Some(0), hops_after: 1, ended_after: true, ..s.clone() }, &[Aspect::Network, Aspect::Ui]),
    ];
    for (name, t, want) in fixtures {
        assert_eq!(broken_by_events(&t), want, "fixture {name}");
    }
}

/// The event rules can fail on a real tick: a pivot is observed as it
/// happened, then with the hop count it reported altered, and with its
/// notice to a paused run dropped.
#[test]
fn a_misreported_pivot_names_its_owner() {
    let pivot = [Command::Pivot {
        target: PivotTarget::Bridge,
    }];
    let mut r = Runner::standard();
    let mut watch = MeterWatch::start(&r);
    r.step(&pivot);
    let seen = watch.observe_events(&r, &pivot);
    assert_eq!(seen.last_hops, Some(1), "the pivot opened: {seen:?}");
    assert!(seen.opens_run, "the first tick is held to the start rule");
    assert_eq!(broken_by_events(&seen), []);
    let wrong = EventTrans {
        last_hops: Some(0),
        ..seen
    };
    assert_eq!(broken_by_events(&wrong), [Aspect::Network]);

    let mut r = Runner::standard();
    r.step(&[Command::Pause { on: true }]);
    let mut watch = MeterWatch::start(&r);
    r.step(&pivot);
    let seen = watch.observe_events(&r, &pivot);
    assert_eq!(seen.noticed.len(), 1, "the paused run refused it: {seen:?}");
    assert_eq!(broken_by_events(&seen), []);
    let dropped = EventTrans {
        noticed: vec![],
        ..seen
    };
    assert_eq!(broken_by_events(&dropped), [Aspect::Ui]);
}
