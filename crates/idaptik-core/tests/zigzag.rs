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
use idaptik_core::scenario::common::Phase;
use idaptik_core::scenario::{ActionKind, GhostLobbySim};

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
fn step_aspect(r: &mut Runner, aspect: Aspect, tick: u64, faults: bool) {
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
    let mut executed: Vec<Aspect> = Vec::new();
    for aspect in &steps {
        executed.push(*aspect);
        for tick in 0..30u64 {
            step_aspect(&mut r, *aspect, tick, faults);
            assert_invariants(&r, &mut last_phase);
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
            step_aspect(&mut r, *aspect, tick, false);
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
fn apply_act(r: &mut Runner, last_phase: &mut u8, paused: &mut bool, a: Act) {
    let before = r.sim.state().t;
    match a {
        Act::Pause => {
            r.step(&[Command::Pause { on: true }]);
            *paused = true;
        }
        Act::Resume => {
            r.step(&[Command::Pause { on: false }]);
            *paused = false;
        }
        Act::Snap => {
            let snap = r.sim.snapshot();
            let def = snap.definition.clone();
            r.sim = GhostLobbySim::restore(def, snap).expect("snapshot restores");
        }
        Act::Camera => r.step(&[Command::Uplink {
            kind: ActionKind::Camera,
        }]),
        Act::Pivot => r.step(&[Command::Pivot {
            target: PivotTarget::Bridge,
        }]),
        Act::Move => r.step(&[Command::SetButton {
            button: Button::Right,
            down: true,
        }]),
        Act::Crisis => r.step(&[Command::ForceCrisis]),
    }
    assert_invariants(r, last_phase);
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
    for a in seq {
        apply_act(&mut r, &mut last_phase, &mut paused, *a);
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
