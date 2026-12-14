//! The signal network (ADR-0012), end to end: the Ghost Lobby wiring fixture
//! and its golden, the validator and the one-in/one-out wiring rules, what
//! each kind emits and accepts, series circuits, access, and determinism
//! through snapshot/restore.

use idaptik_core::scenario::floor_graph::floor_graph;
use idaptik_core::scenario::ghost_lobby::ghost_lobby;
use idaptik_core::scenario::ids::SignalId;
use idaptik_core::scenario::signal::ghost_lobby_wiring::{
    GHOST_LOBBY_WIRING_JSON, ghost_lobby_wiring,
};
use idaptik_core::scenario::signal::sim::{
    Access, Readout, Seat, SignalCommand, SignalDenyReason, SignalEvent, SignalSim, SignalSnapshot,
};
use idaptik_core::scenario::signal::{
    InputMode, LinkDef, OutputMode, SIGNAL_FORMAT, SignalDeviceDef, SignalKind, SignalNetworkDef,
    SignalTuning, SignalValidationError, Via, load_signal_network,
};

const D1: &str = "door-d1";
const D2: &str = "door-d2";
const HALL_CAM: &str = "cam-0";
const OFFICE_CAM: &str = "cam-1";
const HALL_LIGHT: &str = "light-hall";
const VACUUM: &str = "vac-0";

fn sim() -> SignalSim {
    SignalSim::new(ghost_lobby_wiring()).expect("the fixture validates")
}

/// The fixture with `links` as the building's own wiring.
fn wired(links: &[(&str, &str)]) -> SignalSim {
    let mut def = ghost_lobby_wiring();
    def.links = links.iter().map(|(f, t)| LinkDef::new(f, t)).collect();
    SignalSim::new(def).expect("valid wiring")
}

fn on(devices: &[&str]) -> Readout {
    let mut r = Readout::default();
    for d in devices {
        r.set(d);
    }
    r
}

fn run(s: &mut SignalSim, readout: &Readout, ticks: u32) -> Vec<SignalEvent> {
    (0..ticks).flat_map(|_| s.step(readout)).collect()
}

fn driven(events: &[SignalEvent], device: &str, on: bool) -> usize {
    let want = SignalEvent::Driven {
        device: device.into(),
        on,
    };
    events.iter().filter(|e| **e == want).count()
}

fn routed(events: &[SignalEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, SignalEvent::VacuumRouted { .. }))
        .count()
}

fn input(s: &SignalSim, device: &str) -> bool {
    s.device(device).expect("device").input
}

fn wire(by: Seat, from: &str, to: &str) -> SignalCommand {
    SignalCommand::Wire {
        by,
        link: LinkDef::new(from, to),
    }
}

fn cut(by: Seat, from: &str, to: &str) -> SignalCommand {
    SignalCommand::Cut {
        by,
        link: LinkDef::new(from, to),
    }
}

fn denied(events: &[SignalEvent]) -> Option<&SignalDenyReason> {
    match events {
        [SignalEvent::Denied { reason, .. }] => Some(reason),
        _ => None,
    }
}

fn bad_wire(events: &[SignalEvent]) -> Vec<SignalValidationError> {
    match denied(events) {
        Some(SignalDenyReason::BadWire { problems }) => problems.clone(),
        other => panic!("expected a bad wire, got {other:?}"),
    }
}

fn only(ids: &[&str], via: Via) -> std::collections::BTreeMap<SignalId, Via> {
    ids.iter().map(|s| (SignalId::from(*s), via)).collect()
}

// --- definition --------------------------------------------------------------

#[test]
fn the_committed_golden_matches_the_derived_network() {
    let parsed: SignalNetworkDef = serde_json::from_str(GHOST_LOBBY_WIRING_JSON).expect("parses");
    assert_eq!(parsed, ghost_lobby_wiring());
}

#[test]
fn the_committed_golden_is_serde_round_trip_stable() {
    let round = serde_json::to_string_pretty(&ghost_lobby_wiring()).expect("serialise");
    assert_eq!(round.trim(), GHOST_LOBBY_WIRING_JSON.trim());
}

#[test]
fn the_fixture_loads_through_the_ums_seam() {
    assert_eq!(
        load_signal_network(GHOST_LOBBY_WIRING_JSON),
        Ok(ghost_lobby_wiring())
    );
}

#[test]
fn every_node_the_fixture_names_exists_in_the_grounded_network() {
    let graph = floor_graph(&ghost_lobby());
    for d in &ghost_lobby_wiring().devices {
        if let Some(node) = &d.node {
            assert!(
                graph.node(node).is_some(),
                "{} names missing node {node}",
                d.id
            );
        }
    }
}

#[test]
fn the_fixture_covers_every_ghost_lobby_door_camera_and_room() {
    let def = ghost_lobby();
    let net = ghost_lobby_wiring();
    let count = |k: SignalKind| net.devices.iter().filter(|d| d.kind == k).count();
    assert_eq!(count(SignalKind::Door), def.doors.len());
    assert_eq!(count(SignalKind::Camera), def.cameras.len());
    assert_eq!(count(SignalKind::Light), def.rooms.len());
    assert_eq!(count(SignalKind::Vacuum), 1);
    assert!(net.links.is_empty(), "the building starts unwired");
}

#[test]
fn each_kind_has_the_output_and_input_the_design_gives_it() {
    use InputMode::{Hold, Toggle, Trigger};
    use OutputMode::{Impulse, Presence};
    let table = [
        (SignalKind::Door, Impulse, Some(Hold)),
        (SignalKind::Light, Impulse, Some(Toggle)),
        (SignalKind::Vacuum, Impulse, Some(Trigger)),
        (SignalKind::Camera, Presence, None),
        (SignalKind::Sensor, Presence, None),
    ];
    for (kind, output, input) in table {
        assert_eq!(kind.output(), output, "{kind:?}");
        assert_eq!(kind.input(), input, "{kind:?}");
    }
}

#[test]
fn the_validator_names_every_authoring_mistake() {
    use SignalValidationError as E;
    let mut def = ghost_lobby_wiring();
    def.format = "idaptik-signal/1".into();
    let dup = def.devices[0].clone();
    def.devices.push(dup);
    def.links = vec![
        LinkDef::new("ghost", D1),
        LinkDef::new(D1, HALL_CAM),
        LinkDef::new(D2, D2),
        LinkDef::new(HALL_CAM, D1),
        LinkDef::new(OFFICE_CAM, D1),
        LinkDef::new(HALL_CAM, D2),
    ];
    let errs = def.validate();
    let want = [
        E::UnsupportedFormat {
            found: "idaptik-signal/1".into(),
        },
        E::DuplicateDevice { id: D1.into() },
        E::UnknownDevice { id: "ghost".into() },
        E::NoInput {
            device: HALL_CAM.into(),
        },
        E::SelfLink { device: D2.into() },
        E::InputTaken { device: D1.into() },
        E::OutputTaken {
            device: HALL_CAM.into(),
        },
    ];
    for w in &want {
        assert!(errs.contains(w), "missing {w:?} in {errs:?}");
    }
    assert!(load_signal_network(&serde_json::to_string(&def).unwrap()).is_err());
}

#[test]
fn a_loop_is_refused_however_long() {
    let def = SignalNetworkDef {
        links: vec![
            LinkDef::new(D1, D2),
            LinkDef::new(D2, HALL_LIGHT),
            LinkDef::new(HALL_LIGHT, D1),
        ],
        ..ghost_lobby_wiring()
    };
    assert_eq!(
        def.validate(),
        vec![SignalValidationError::Loop {
            device: HALL_LIGHT.into()
        }]
    );
}

#[test]
fn the_format_tag_is_v2() {
    assert_eq!(SIGNAL_FORMAT, "idaptik-signal/2");
    assert_eq!(ghost_lobby_wiring().format, SIGNAL_FORMAT);
}

// --- outputs -----------------------------------------------------------------

#[test]
fn a_camera_signals_for_as_long_as_anyone_is_in_view() {
    let mut s = wired(&[(HALL_CAM, D1)]);
    run(&mut s, &on(&[HALL_CAM]), 30);
    assert!(input(&s, D1), "still on after 30 ticks in view");
    run(&mut s, &Readout::default(), 1);
    assert!(!input(&s, D1), "off the tick the view clears");
}

#[test]
fn a_sensor_signals_like_a_camera() {
    let mut def = ghost_lobby_wiring();
    def.devices.push(SignalDeviceDef {
        id: "sensor-hall".into(),
        kind: SignalKind::Sensor,
        label: "hall motion".into(),
        node: None,
        room: Some("hall".into()),
        start_on: false,
        hidden: true,
    });
    def.links = vec![LinkDef::new("sensor-hall", D1)];
    let mut s = SignalSim::new(def).expect("valid");
    run(&mut s, &on(&["sensor-hall"]), 10);
    assert!(input(&s, D1));
    run(&mut s, &Readout::default(), 1);
    assert!(!input(&s, D1));
}

#[test]
fn a_door_fires_one_impulse_as_it_opens_and_one_as_it_closes() {
    let mut s = wired(&[(D2, VACUUM)]);
    run(&mut s, &Readout::default(), 3);
    // Opening: one tick of signal, however long it stays open.
    let mut ev = run(&mut s, &on(&[D2]), 1);
    assert!(input(&s, VACUUM));
    ev.extend(run(&mut s, &on(&[D2]), 20));
    assert!(!input(&s, VACUUM), "a steady open door sends nothing");
    assert_eq!(routed(&ev), 1);
    // Closing: one more.
    run(&mut s, &Readout::default(), 1);
    assert!(input(&s, VACUUM));
    run(&mut s, &Readout::default(), 1);
    assert!(!input(&s, VACUUM));
}

#[test]
fn a_light_fires_one_impulse_as_it_goes_on_or_off() {
    let mut s = wired(&[(HALL_LIGHT, VACUUM)]);
    run(&mut s, &on(&[HALL_LIGHT]), 5);
    assert!(!input(&s, VACUUM), "a steady light sends nothing");
    run(&mut s, &Readout::default(), 1);
    assert!(input(&s, VACUUM), "going dark is a change");
    run(&mut s, &Readout::default(), 1);
    assert!(!input(&s, VACUUM));
}

#[test]
fn the_first_tick_reports_no_change() {
    let mut s = wired(&[(D2, VACUUM)]);
    run(&mut s, &on(&[D2]), 1);
    assert!(
        !input(&s, VACUUM),
        "a door already open at the start is not opening"
    );
}

// --- inputs ------------------------------------------------------------------

fn lit(s: &SignalSim, light: &str) -> bool {
    s.device(light).expect("light").on
}

#[test]
fn lights_start_as_the_floor_says() {
    let s = sim();
    for d in &s.definition().devices {
        if d.kind == SignalKind::Light {
            assert!(d.start_on, "{}", d.id);
            assert!(lit(&s, d.id.as_str()));
        }
    }
}

#[test]
fn a_light_flips_once_each_time_its_signal_comes_on() {
    let mut s = wired(&[(HALL_CAM, HALL_LIGHT)]);
    // Seen: one flip, however long the view lasts.
    let ev = run(&mut s, &on(&[HALL_CAM]), 30);
    assert!(!lit(&s, HALL_LIGHT));
    let flips = |ev: &[SignalEvent]| {
        ev.iter()
            .filter(|e| matches!(e, SignalEvent::Switched { .. }))
            .count()
    };
    assert_eq!(flips(&ev), 1);
    // The view clears: no flip back.
    let ev = run(&mut s, &Readout::default(), 10);
    assert_eq!(flips(&ev), 0);
    assert!(!lit(&s, HALL_LIGHT));
    // Seen again: flipped back on.
    run(&mut s, &on(&[HALL_CAM]), 1);
    assert!(lit(&s, HALL_LIGHT));
}

#[test]
fn cutting_a_lights_wire_leaves_it_as_it_was() {
    let mut s = wired(&[(HALL_CAM, HALL_LIGHT)]);
    run(&mut s, &on(&[HALL_CAM]), 2);
    assert!(!lit(&s, HALL_LIGHT));
    let all = Access::everyone(s.definition(), Via::Hand);
    s.apply(&cut(Seat::Infiltrator, HALL_CAM, HALL_LIGHT), &all);
    run(&mut s, &on(&[HALL_CAM]), 5);
    assert!(!lit(&s, HALL_LIGHT), "still off, and no longer switchable");
}

#[test]
fn only_a_light_has_a_start_state() {
    let mut def = ghost_lobby_wiring();
    def.devices[0].start_on = true;
    assert_eq!(
        def.validate(),
        vec![SignalValidationError::StartOnNonLight { device: D1.into() }]
    );
}

#[test]
fn a_door_is_held_while_its_signal_is_on_and_released_when_it_goes() {
    let mut s = wired(&[(HALL_CAM, D1)]);
    let ev = run(&mut s, &on(&[HALL_CAM]), 40);
    assert_eq!(driven(&ev, D1, true), 1, "held once, not every tick");
    let ev = run(&mut s, &Readout::default(), 5);
    assert_eq!(driven(&ev, D1, false), 1);
}

#[test]
fn the_vacuum_runs_on_any_signal_however_short() {
    let mut s = wired(&[(D2, VACUUM)]);
    run(&mut s, &Readout::default(), 2);
    // A one-tick impulse is enough.
    let ev = run(&mut s, &on(&[D2]), 1);
    assert_eq!(routed(&ev), 1);
}

#[test]
fn the_vacuum_needs_a_fresh_signal_after_its_route() {
    let mut s = wired(&[(HALL_CAM, VACUUM)]);
    // Seen: the vacuum sets off.
    let ev = run(&mut s, &on(&[HALL_CAM]), 1);
    assert_eq!(routed(&ev), 1);
    // Still seen while it runs, and after it docks: no second run.
    let ev = run(&mut s, &on(&[HALL_CAM, VACUUM]), 50);
    assert_eq!(routed(&ev), 0);
    let ev = run(&mut s, &on(&[HALL_CAM]), 50);
    assert_eq!(
        routed(&ev),
        0,
        "a signal held past the route does not rerun it"
    );
    // The view clears and is filled again: a new signal, a new run.
    run(&mut s, &Readout::default(), 1);
    let ev = run(&mut s, &on(&[HALL_CAM]), 1);
    assert_eq!(routed(&ev), 1);
}

#[test]
fn a_signal_arriving_mid_route_is_spent() {
    let mut s = wired(&[(HALL_CAM, VACUUM)]);
    run(&mut s, &on(&[VACUUM]), 3);
    let ev = run(&mut s, &on(&[HALL_CAM, VACUUM]), 3);
    assert_eq!(routed(&ev), 0, "already running");
    let ev = run(&mut s, &on(&[HALL_CAM]), 20);
    assert_eq!(
        routed(&ev),
        0,
        "the signal that arrived mid-route does not queue a run"
    );
}

// --- series circuits -----------------------------------------------------------

#[test]
fn a_chain_passes_its_signal_down_one_wire_a_tick() {
    // camera -> D1 -> D2 -> hall light: the camera seeing someone holds both
    // doors open and lights the hall, one wire further each tick.
    let mut s = wired(&[(HALL_CAM, D1), (D1, D2), (D2, HALL_LIGHT)]);
    let seen = on(&[HALL_CAM]);
    run(&mut s, &seen, 1);
    assert!(input(&s, D1) && !input(&s, D2) && !input(&s, HALL_LIGHT));
    run(&mut s, &seen, 1);
    assert!(input(&s, D2) && !input(&s, HALL_LIGHT));
    run(&mut s, &seen, 1);
    assert!(input(&s, HALL_LIGHT));
    run(&mut s, &seen, 50);
    assert!(input(&s, D1) && input(&s, D2) && input(&s, HALL_LIGHT));
}

#[test]
fn a_device_in_a_chain_adds_its_own_impulses() {
    // D1 is not driven, but Billy badges through it: its opening impulse
    // still goes down the chain.
    let mut s = wired(&[(D1, D2)]);
    run(&mut s, &Readout::default(), 2);
    run(&mut s, &on(&[D1]), 1);
    assert!(input(&s, D2));
}

// --- the rules of wiring -------------------------------------------------------

#[test]
fn one_input_and_one_output_per_device() {
    let mut s = sim();
    let all = Access::everyone(s.definition(), Via::Remote);
    assert!(denied(&s.apply(&wire(Seat::Hacker, HALL_CAM, D1), &all)).is_none());
    assert_eq!(
        bad_wire(&s.apply(&wire(Seat::Hacker, OFFICE_CAM, D1), &all)),
        vec![SignalValidationError::InputTaken { device: D1.into() }]
    );
    assert_eq!(
        bad_wire(&s.apply(&wire(Seat::Hacker, HALL_CAM, D2), &all)),
        vec![SignalValidationError::OutputTaken {
            device: HALL_CAM.into()
        }]
    );
    assert_eq!(
        bad_wire(&s.apply(&wire(Seat::Hacker, D1, HALL_CAM), &all)),
        vec![SignalValidationError::NoInput {
            device: HALL_CAM.into()
        }]
    );
}

#[test]
fn a_wire_that_would_close_a_loop_is_refused() {
    let mut s = wired(&[(D1, D2), (D2, HALL_LIGHT)]);
    let all = Access::everyone(s.definition(), Via::Remote);
    assert_eq!(
        bad_wire(&s.apply(&wire(Seat::Hacker, HALL_LIGHT, D1), &all)),
        vec![SignalValidationError::Loop {
            device: HALL_LIGHT.into()
        }]
    );
}

#[test]
fn there_is_no_wire_budget() {
    let mut s = sim();
    let all = Access::everyone(s.definition(), Via::Remote);
    let chain = [
        (HALL_CAM, D1),
        (D1, D2),
        (D2, "door-d3"),
        ("door-d3", "door-d4"),
        ("door-d4", "light-kitchen"),
        ("light-kitchen", HALL_LIGHT),
        (HALL_LIGHT, VACUUM),
    ];
    for (f, t) in chain {
        let ev = s.apply(&wire(Seat::Infiltrator, f, t), &all);
        assert!(denied(&ev).is_none(), "{f} -> {t}: {ev:?}");
    }
    assert_eq!(s.state().links.len(), chain.len());
}

#[test]
fn the_buildings_own_wires_can_be_cut() {
    let mut s = wired(&[(HALL_CAM, D1)]);
    let all = Access::everyone(s.definition(), Via::Remote);
    let ev = s.apply(&cut(Seat::Infiltrator, HALL_CAM, D1), &all);
    assert!(matches!(ev.as_slice(), [SignalEvent::Cut { .. }]), "{ev:?}");
    assert!(s.state().links.is_empty());
    assert_eq!(
        denied(&s.apply(&cut(Seat::Infiltrator, HALL_CAM, D1), &all)),
        Some(&SignalDenyReason::NoSuchWire)
    );
}

// --- access ----------------------------------------------------------------------

#[test]
fn a_seat_wires_only_what_it_can_touch_at_the_receiving_end() {
    let mut s = sim();
    let access = Access {
        infiltrator: only(&[D1], Via::Hand),
        hacker: only(&[], Via::Remote),
    };
    // The sending end need not be within reach.
    assert!(denied(&s.apply(&wire(Seat::Infiltrator, HALL_CAM, D1), &access)).is_none());
    assert_eq!(
        denied(&s.apply(&wire(Seat::Infiltrator, OFFICE_CAM, D2), &access)),
        Some(&SignalDenyReason::NoAccess { device: D2.into() })
    );
    assert_eq!(
        denied(&s.apply(&cut(Seat::Hacker, HALL_CAM, D1), &access)),
        Some(&SignalDenyReason::NoAccess { device: D1.into() })
    );
}

#[test]
fn both_seats_wire_alike_and_pay_by_means_not_seat() {
    let tuning = SignalTuning::default();
    for via in [Via::Hand, Via::Remote] {
        for by in [Seat::Infiltrator, Seat::Hacker] {
            let mut s = sim();
            let reach = only(&[D1], via);
            let access = Access {
                infiltrator: reach.clone(),
                hacker: reach,
            };
            let ev = s.apply(&wire(by, HALL_CAM, D1), &access);
            assert_eq!(
                ev,
                vec![SignalEvent::Wired {
                    link: LinkDef::new(HALL_CAM, D1),
                    by,
                    cost: tuning.cost(via),
                }],
                "{by:?} {via:?}"
            );
        }
    }
}

#[test]
fn by_hand_costs_time_and_remotely_costs_bandwidth() {
    let t = SignalTuning::default();
    assert!(t.by_hand.busy_ticks > 0 && t.by_hand.bandwidth == 0);
    assert!(t.remote.bandwidth > 0 && t.remote.busy_ticks == 0);
}

// --- determinism -------------------------------------------------------------------

/// A scripted run: commands at fixed ticks, the world changing underneath.
fn scripted(s: &mut SignalSim, from: u32, to: u32) -> Vec<SignalEvent> {
    let all = Access::everyone(s.definition(), Via::Remote);
    let mut out = Vec::new();
    for t in from..to {
        match t {
            5 => out.extend(s.apply(&wire(Seat::Hacker, HALL_CAM, D1), &all)),
            9 => out.extend(s.apply(&wire(Seat::Infiltrator, D1, VACUUM), &all)),
            30 => out.extend(s.apply(&cut(Seat::Hacker, D1, VACUUM), &all)),
            31 => out.extend(s.apply(&wire(Seat::Hacker, D1, HALL_LIGHT), &all)),
            _ => {}
        }
        let mut r = Readout::default();
        if (20..60).contains(&t) || (80..90).contains(&t) {
            r.set(HALL_CAM);
        }
        if (22..62).contains(&t) {
            r.set(D1);
        }
        out.extend(s.step(&r));
    }
    out
}

#[test]
fn a_run_is_a_pure_function_of_its_commands() {
    let a = scripted(&mut sim(), 0, 300);
    let b = scripted(&mut sim(), 0, 300);
    assert!(a.len() > 5, "{a:?}");
    assert_eq!(a, b);
}

#[test]
fn a_restored_snapshot_continues_identically() {
    let mut straight = sim();
    let mut whole = scripted(&mut straight, 0, 45);
    whole.extend(scripted(&mut straight, 45, 300));

    let mut first = sim();
    let mut split = scripted(&mut first, 0, 45);
    let json = serde_json::to_string(&first.snapshot()).expect("serialise");
    let snap: SignalSnapshot = serde_json::from_str(&json).expect("parse");
    let mut resumed = SignalSim::restore(snap).expect("restores");
    split.extend(scripted(&mut resumed, 45, 300));

    assert_eq!(whole, split);
    assert_eq!(straight.state(), resumed.state());
}

#[test]
fn a_snapshot_with_the_wrong_format_is_refused() {
    let mut snap = sim().snapshot();
    snap.format = "idaptik-signal-snapshot/1".into();
    assert!(SignalSim::restore(snap).is_err());
}

/// A snapshot must describe a run that could have happened, so its wires are
/// checked with the same predicate that gates a live `Wire`. `step` cannot see
/// an unresolvable link — it skips it — so without this a bad snapshot restores
/// into a run that is quietly missing a circuit.
#[test]
fn a_snapshot_wire_to_a_device_that_does_not_exist_is_refused() {
    let unknown = SignalValidationError::UnknownDevice {
        id: SignalId::from("door-nowhere"),
    };
    let ghost = LinkDef::new(HALL_CAM, "door-nowhere");
    let mut snap = wired(&[(HALL_CAM, D1)]).snapshot();
    snap.state.links.push(ghost);
    match SignalSim::restore(snap) {
        Err(errs) => assert!(errs.contains(&unknown), "{errs:?}"),
        Ok(_) => panic!("a wire to a device that does not exist must not restore"),
    }
}

#[test]
fn a_snapshot_that_feeds_one_input_from_two_devices_is_refused() {
    let taken = SignalValidationError::InputTaken {
        device: SignalId::from(D1),
    };
    let mut snap = wired(&[(HALL_CAM, D1)]).snapshot();
    snap.state.links.push(LinkDef::new("light-kitchen", D1));
    match SignalSim::restore(snap) {
        Err(errs) => assert!(errs.contains(&taken), "{errs:?}"),
        Ok(_) => panic!("a second wire into one input must not restore"),
    }
}

#[test]
fn a_snapshot_wire_that_closes_a_loop_is_refused() {
    let looped = SignalValidationError::Loop {
        device: SignalId::from(D2),
    };
    let mut snap = wired(&[(D1, D2)]).snapshot();
    snap.state.links.push(LinkDef::new(D2, D1));
    match SignalSim::restore(snap) {
        Err(errs) => assert!(errs.contains(&looped), "{errs:?}"),
        Ok(_) => panic!("a wire that closes a loop must not restore"),
    }
}

/// The control for the three refusals above: cutting a wire is legal in play,
/// so a snapshot with a cut wire is a state the run really can reach.
#[test]
fn a_snapshot_with_a_cut_wire_still_restores() {
    let mut snap = wired(&[(HALL_CAM, D1), (D1, D2)]).snapshot();
    assert_eq!(snap.state.links.len(), 2);
    snap.state.links.retain(|l| l.to != SignalId::from(D2));
    match SignalSim::restore(snap) {
        Ok(restored) => assert_eq!(restored.state().links.len(), 1),
        Err(errs) => panic!("a cut wire is reachable in play: {errs:?}"),
    }
}

#[test]
fn a_snapshot_with_reordered_device_state_is_refused() {
    let mut snap = sim().snapshot();
    assert!(snap.state.devices.len() > 1);
    snap.state.devices.swap(0, 1);
    assert!(
        SignalSim::restore(snap).is_err(),
        "device state must not silently adopt a neighbour's identity"
    );
}

// --- inert devices (ADR-0016) ------------------------------------------------

/// `on` with `ids` held inert: no supply, damaged or warming up.
fn unpowered(on_ids: &[&str], ids: &[&str]) -> Readout {
    let mut r = on(on_ids);
    for id in ids {
        r.unpower(id);
    }
    r
}

#[test]
fn an_inert_device_emits_nothing_and_ignores_its_input() {
    let mut s = wired(&[(HALL_CAM, D1), (OFFICE_CAM, HALL_LIGHT)]);
    run(&mut s, &unpowered(&[HALL_CAM], &[HALL_CAM]), 3);
    assert!(!input(&s, D1), "a blind camera does not trip");
    let ev = run(&mut s, &unpowered(&[OFFICE_CAM], &[HALL_LIGHT]), 3);
    assert!(lit(&s, HALL_LIGHT), "a dead light is not switched");
    assert!(
        !ev.iter().any(|e| matches!(e, SignalEvent::Switched { .. })),
        "{ev:?}"
    );
}

#[test]
fn a_signal_held_through_an_outage_does_not_fire_on_restore() {
    let mut s = wired(&[(HALL_CAM, HALL_LIGHT)]);
    run(&mut s, &unpowered(&[HALL_CAM], &[HALL_LIGHT]), 5);
    run(&mut s, &on(&[HALL_CAM]), 5);
    assert!(lit(&s, HALL_LIGHT), "no edge was delivered while inert");
}
