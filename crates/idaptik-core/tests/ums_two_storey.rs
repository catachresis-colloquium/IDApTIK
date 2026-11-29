//! A UMS-generated two-storey building, played through the game's own loader.
//!
//! The package in `fixtures/ums/` is compiled by Universal Modding Studio from
//! `profiles/idaptik/v1/two-storey.ums.json` (its `idaptik-two-storey-building`
//! generator over this repo's authoritative Ghost Lobby). The game owns the
//! verdict: these tests load it exactly as any package is loaded, then play
//! every route through it, lift included. Regenerate the fixture with UMS's
//! `ums-profile compile-idaptik` when the generator or the contract changes.

mod route;

use idaptik_core::package::{load_package, run_package};
use idaptik_core::scenario::common::ExtractMethod;
use idaptik_core::scenario::definition::ScenarioDefinition;
use idaptik_core::scenario::event::{Event, LiftRider};
use route::Route;

const PACKAGE: &str = include_str!("../../../fixtures/ums/two-storey.idaptik-package.json");

fn building() -> ScenarioDefinition {
    load_package(PACKAGE)
        .expect("the game accepts the UMS package")
        .package
        .scenario
}

#[test]
fn the_game_accepts_and_replays_the_generated_package() {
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
    let result = run_package(loaded).expect("runs");
    assert!(result.replay_equal, "deterministic replay");
    assert!(result.package_guarantees_met, "its guarantees hold");
}

#[test]
fn it_is_two_storeys_with_a_lift_between_them() {
    let def = building();
    assert_eq!(def.storeys.len(), 2);
    assert_eq!(def.lifts.len(), 1);
    let ground = def.storey("ground").expect("ground");
    let first = def.storey("first").expect("first");
    let on = |room: &str| {
        let r = def
            .rooms
            .iter()
            .find(|r| r.id.as_str() == room)
            .expect(room);
        def.storey_at(r.x)
    };
    assert_eq!(on("kitchen"), Some(ground));
    assert_eq!(on("exit"), Some(ground));
    assert_eq!(on("office"), Some(first));
    assert_eq!(on("laundry"), Some(first));
}

#[test]
fn up_the_lift_and_down_the_laundry_chute() {
    let mut r = Route::new(building());
    r.hacker_on_the_bridge();
    r.ride_the_lift();
    let def = r.sim.definition();
    assert_eq!(def.storey_at(r.centre()), def.storey("first"), "upstairs");
    assert!(r.saw(|e| matches!(
        e,
        Event::LiftDeparted {
            rider: Some(LiftRider::Infiltrator),
            ..
        }
    )));
    r.leave_by_the_chute();
    r.assert_got_out(ExtractMethod::LaundryChute);
}

#[test]
fn note_first_then_up_and_out_by_the_chute() {
    let mut r = Route::new(building());
    r.hacker_on_the_bridge();
    r.take_the_note();
    r.ride_the_lift();
    r.leave_by_the_chute();
    r.assert_got_out(ExtractMethod::LaundryChute);
    assert!(r.sim.state().player.has_note);
}

#[test]
fn up_and_back_down_and_out_of_the_service_exit() {
    let mut r = Route::new(building());
    r.hacker_on_the_bridge();
    r.ride_the_lift();
    r.ride_the_lift();
    let def = r.sim.definition();
    assert_eq!(def.storey_at(r.centre()), def.storey("ground"), "back down");
    r.leave_by_the_service_exit();
    r.assert_got_out(ExtractMethod::ServiceExit);
}
