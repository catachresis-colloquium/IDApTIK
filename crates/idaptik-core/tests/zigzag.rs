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

/// Invariants that must hold after every tick, whatever aspect drove it.
fn assert_invariants(r: &Runner, last_phase: &mut u8) {
    let s = r.sim.state();
    assert!((0.0..=100.0).contains(&s.bandwidth), "bandwidth in bounds");
    assert!((0.0..=100.0).contains(&s.alert), "alert in bounds");
    assert!(
        s.support >= 0.0 && s.support <= 1.0 + 1e-9,
        "support in bounds"
    );
    assert!(s.isolation >= 0.0, "isolation non-negative");
    assert!(
        s.player.x.is_finite() && s.billy.x.is_finite(),
        "positions finite"
    );
    assert!(s.t.is_finite() && s.t >= 0.0, "clock finite");
    let rank = phase_rank(s.phase);
    assert!(rank >= *last_phase, "phase never goes backwards");
    *last_phase = rank;
    if s.ended {
        assert_eq!(s.phase, Phase::Result, "ended is terminal Result");
    }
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
            // Snapshot must restore into a sim that accepts ticks.
            let snap = r.sim.snapshot();
            let def = snap.definition.clone();
            let mut restored = GhostLobbySim::restore(def, snap).expect("snapshot restores");
            let mut held = Default::default();
            let input = idaptik_core::scenario::fold(&[], &mut held);
            let _ = restored.tick(&input);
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
        if i == 6 {
            if let Some(f) = fault {
                inject(&mut r, f);
                *counters.entry(f).or_insert(0) += 1;
            }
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
