//! Slice 2 of #334: the embassy + warehouse mission as a loadable package.
//!
//! `fixtures/missions/embassy-warehouse.idaptik-package.json` is the
//! hand-authored two-building package on existing verbs: embassy basement
//! (two-phase vault), a shared ground storey (embassy entrance/security,
//! street with the hacker van, warehouse floor/den), embassy first and
//! second floors (upstairs key information), and warehouse platforms. One
//! guard (Billy). This proves the package loads, validates and replays
//! deterministically through the game's own loader, and the route test
//! below scripts the completable path: upstairs key information releases
//! the gate, papers are taken from the vault, and extraction ends in a
//! successful debrief, a negative control asserts the vault gate
//! refuses before the upstairs key is read, and two failable routes
//! assert that waiting at the entrance ends caught when the hacker keeps
//! its camera looped and in lockdown when nobody does. It does not claim
//! foam/jammer/clock mechanics (later slices of #334).

use idaptik_core::package::{load_package, run_package};
use idaptik_core::scenario::definition::ScenarioDefinition;

const PACKAGE: &str =
    include_str!("../../../fixtures/missions/embassy-warehouse.idaptik-package.json");

fn mission() -> ScenarioDefinition {
    load_package(PACKAGE)
        .expect("the game accepts the embassy + warehouse package")
        .package
        .scenario
}

#[test]
fn the_game_accepts_and_replays_the_mission_package() {
    let loaded = load_package(PACKAGE).expect("accepted");
    let ids = &loaded.semantic_validation_ids;
    for id in [
        "storeys.disjoint",
        "storeys.rooms_on_storey",
        "storeys.tiled",
        "lifts.well_formed",
    ] {
        assert!(ids.iter().any(|i| i == id), "{id} was checked");
    }
    // Room presence, preserved from the reconciled #337 package test.
    let rooms: Vec<&str> = loaded
        .package
        .scenario
        .rooms
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    for room in [
        "embassy-entrance",
        "vault",
        "security-office",
        "warehouse-den",
        "platforms",
        "street",
    ] {
        assert!(rooms.contains(&room), "{room} present");
    }
    let result = run_package(loaded).expect("runs");
    assert!(result.replay_equal, "deterministic replay");
    assert!(result.package_guarantees_met, "its guarantees hold");
}

#[test]
fn two_buildings_share_the_ground_and_a_level() {
    let def = mission();
    assert_eq!(def.scenario_id, "embassy-warehouse-001");
    assert_eq!(def.storeys.len(), 5);
    let level = |id: &str| def.storeys[def.storey(id).expect(id)].level;
    assert_eq!(level("embassy-basement"), -1);
    assert_eq!(level("ground"), 0);
    assert_eq!(level("embassy-upper-1"), 1);
    assert_eq!(level("embassy-upper-2"), 2);
    // The second building's platforms are also level 1: levels repeat
    // across buildings, spans do not.
    assert_eq!(level("warehouse-platforms"), 1);

    let on = |room: &str| {
        let r = def
            .rooms
            .iter()
            .find(|r| r.id.as_str() == room)
            .expect(room);
        def.storey_at(r.x)
    };
    assert_eq!(on("vault"), def.storey("embassy-basement"));
    // Embassy, street and warehouse floor are one walkable ground storey.
    assert_eq!(on("embassy-entrance"), def.storey("ground"));
    assert_eq!(on("street"), def.storey("ground"));
    assert_eq!(on("warehouse-den"), def.storey("ground"));
    assert_eq!(on("security-office"), def.storey("embassy-upper-1"));
    assert_eq!(on("maintenance"), def.storey("embassy-upper-2"));
    assert_eq!(on("platforms"), def.storey("warehouse-platforms"));
}

#[test]
fn each_building_has_its_own_lift_and_the_objectives_are_placed() {
    let def = mission();
    assert_eq!(def.lifts.len(), 2);
    let stops = |id: &str| {
        def.lifts
            .iter()
            .find(|l| l.id == id)
            .expect(id)
            .stops
            .iter()
            .map(|s| s.storey.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        stops("embassy-lift"),
        [
            "embassy-basement",
            "ground",
            "embassy-upper-1",
            "embassy-upper-2"
        ]
    );
    assert_eq!(stops("warehouse-hoist"), ["ground", "warehouse-platforms"]);

    let room_of = |id: &str| {
        def.objectives
            .iter()
            .find(|o| o.id.as_str() == id)
            .expect(id)
            .room
            .as_ref()
            .map(|r| r.as_str().to_owned())
    };
    assert_eq!(room_of("papers").as_deref(), Some("vault"));
    assert_eq!(room_of("bonus").as_deref(), Some("warehouse-den"));
    assert_eq!(room_of("exit").as_deref(), Some("street"));
}

mod route;
use idaptik_core::scenario::command::{Button, Command};
use idaptik_core::scenario::common::{ExtractMethod, Outcome};
use idaptik_core::scenario::complement::{ComplementConfig, HackerComplement};
use idaptik_core::scenario::event::Event;
use idaptik_core::scenario::tuning::ActionKind;
use route::Route;

#[test]
fn upstairs_key_then_papers_then_street_extraction_with_debrief() {
    let mut r = Route::new(mission());
    r.hacker_on_the_bridge();
    // Garden path: ground -> upper-1, read vault key information.
    r.ride_the_lift();
    r.walk_to(3860.0, 10.0);
    r.hold_interact_until(240, |sim| sim.state().gates.iter().any(|g| g.unlocked));
    assert!(
        r.saw(|e| matches!(e, Event::GateUnlocked { .. })),
        "gate released upstairs"
    );
    // upper-1 -> upper-2 -> basement (lift wraps), through gated D1.
    r.ride_the_lift();
    r.ride_the_lift();
    r.take_the_note();
    assert!(r.sim.state().player.has_note, "papers taken from vault");
    // basement -> ground, escape east to street/van extraction line.
    r.ride_the_lift();
    r.leave_by_the_service_exit();
    r.assert_got_out(ExtractMethod::ServiceExit);
}

#[test]
fn hacker_complement_pivots_and_respects_the_gate() {
    let def = mission();
    let sim = idaptik_core::scenario::GhostLobbySim::new(
        def.clone(),
        idaptik_core::scenario::command::RunConfig::standard(),
        7,
    )
    .expect("valid");
    let mut c = HackerComplement::new(ComplementConfig {
        reaction_ticks: 1,
        door_cooldown_ticks: 1,
    });
    let first = c.commands(&def, sim.state());
    assert_eq!(first.len(), 1, "pivots once first");
    // Player spawns far from D1; no door ask is fabricated.
    assert!(c.commands(&def, sim.state()).is_empty());
}

#[test]
fn wiring_panel_is_derived_for_the_package() {
    let def = idaptik_core::scenario::signal::ghost_lobby_wiring::ready_to_play(mission());
    assert!(def.consoles.iter().any(|c| {
        c.id == "van-deck"
            && c.caps
                .contains(&idaptik_core::scenario::definition::ConsoleCap::Wiring)
    }));
    let signal = def.signal.expect("derived signal network");
    assert!(
        !signal.devices.is_empty(),
        "wiring devices derived, not authored"
    );
}

/// Negative control for the upstairs-key gate (#334): replay knowledge
/// alone must not trivialise the vault. Going straight to the basement
/// without reading the upstairs key information, pressing east at the
/// gated vault door (D1, x 320 in the fixture) while the hacker
/// repeatedly asks for a door hold must not open it, release the gate,
/// or let the infiltrator reach the papers. The paired positive is
/// `upstairs_key_then_papers_then_street_extraction_with_debrief`.
#[test]
fn vault_gate_refuses_before_upstairs_key_is_read() {
    let mut r = Route::new(mission());
    r.hacker_on_the_bridge();
    // Ground -> upper-1 -> upper-2 -> basement (lift wraps), passing the
    // key floor without holding interact at the key information.
    r.ride_the_lift();
    r.ride_the_lift();
    r.ride_the_lift();
    assert!(
        r.sim.state().gates.iter().all(|g| !g.unlocked),
        "gate still locked without the upstairs key"
    );
    // Reach the west side of gated D1, then press east for a bounded
    // attempt (300 ticks) with the hacker asking for a door hold.
    r.walk_to(300.0, 6.0);
    assert!(r.centre() > 290.0, "reached the gated door approach");
    r.button(Button::Right, true);
    for tick in 0..300 {
        if tick % 31 == 0 {
            r.tick(&[Command::Uplink {
                kind: ActionKind::Door,
            }]);
        } else {
            r.tick(&[]);
        }
        assert!(!r.ended(), "attempt must not end the run");
    }
    r.button(Button::Right, false);
    assert!(
        r.centre() < 320.0,
        "infiltrator did not cross gated D1 (centre {:.1})",
        r.centre()
    );
    let d1 = r
        .sim
        .state()
        .doors
        .iter()
        .find(|d| d.x == 320.0)
        .expect("gated door D1 at x 320");
    assert!(d1.open <= 0.0, "gated door stayed shut");
    assert!(
        !r.saw(|e| matches!(e, Event::GateUnlocked { .. })),
        "no gate release without the upstairs key"
    );
    assert!(
        !r.sim.state().player.has_note,
        "papers not taken through the locked gate"
    );
}

/// Four minutes of ticks: the bound on both waits below. Standard arrival is
/// 55-75 s, which leaves room for crisis, any rescue displacement, and Billy
/// closing in.
const WAIT_BUDGET: u32 = 60 * 240;

/// Failable route (#334): the mission must be losable, not only
/// completable. An infiltrator who never leaves the embassy entrance
/// (spawn x 1072, embassy-entrance room) is still standing there when
/// Billy's arrival timer tips the floor into crisis and he enters at
/// the fixture's crisis_x 1040 in the same room, within collision
/// radius of the spawn. Standing exposed through that arrival — past
/// any one automatic rescue — must end the run caught, with the
/// papers untaken.
///
/// The hacker has to keep `cam-entrance` looped for the wait to last that
/// long: its sweep covers the spawn, and left alone it locks the building
/// down before Billy's earliest arrival (the paired
/// `waiting_in_view_of_the_entrance_camera_ends_in_lockdown`). The loop
/// hides nothing from Billy himself. The paired positive is
/// `upstairs_key_then_papers_then_street_extraction_with_debrief`.
#[test]
fn waiting_exposed_at_the_entrance_ends_caught() {
    let mut r = Route::new(mission());
    r.hacker_on_the_bridge();
    // Just past the camera action's cooldown, so every ask is accepted.
    let every = (r.sim.definition().actions[&ActionKind::Camera].cooldown * 60.0) as u32 + 3;
    for tick in 0..WAIT_BUDGET {
        if r.ended() {
            break;
        }
        if tick % every == 0 {
            r.tick(&[Command::Uplink {
                kind: ActionKind::Camera,
            }]);
        } else {
            r.tick(&[]);
        }
    }
    assert!(
        !r.saw(|e| matches!(e, Event::CameraFlag { .. })),
        "the looped camera never flagged the infiltrator"
    );
    assert!(
        r.saw(|e| matches!(e, Event::CrisisBegan { .. })),
        "Billy's arrival tipped the floor into crisis"
    );
    assert!(r.ended(), "the exposed wait ended the run");
    let debrief = r.sim.debrief().expect("debrief");
    assert!(!debrief.success, "a caught run is not a success");
    assert_eq!(debrief.reason, Outcome::Caught);
    assert!(
        !r.sim.state().player.has_note,
        "papers not taken on the failable route"
    );
}

/// The other way to lose by waiting (#334): with nobody on the cameras,
/// `cam-entrance` flags the infiltrator standing at the spawn again and
/// again, each flag raises the alert, and the building locks down before
/// Billy's countdown has run out.
#[test]
fn waiting_in_view_of_the_entrance_camera_ends_in_lockdown() {
    let mut r = Route::new(mission());
    for _ in 0..WAIT_BUDGET {
        if r.ended() {
            break;
        }
        r.tick(&[]);
    }
    assert!(
        r.saw(|e| matches!(e, Event::CameraFlag { room } if room.as_str() == "embassy-entrance")),
        "the entrance camera flagged the infiltrator"
    );
    assert!(
        !r.saw(|e| matches!(e, Event::CrisisBegan { .. })),
        "the lockdown came before Billy did"
    );
    assert!(r.ended(), "the watched wait ended the run");
    let debrief = r.sim.debrief().expect("debrief");
    assert!(!debrief.success, "a lockdown is not a success");
    assert_eq!(debrief.reason, Outcome::Lockdown);
    assert!(
        !r.sim.state().player.has_note,
        "papers not taken on the failable route"
    );
}
