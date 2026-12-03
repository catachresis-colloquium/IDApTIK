//! The played floor's routes, driven end to end.
//!
//! Each test plays one real way through the rooftop Ghost Lobby — both seats,
//! from the roof to an extraction — with a fixed seed, and asserts that it
//! still works and how it ended. They are the floor's regression net: a change
//! to Billy, the doors, the wiring or the tuning that quietly closes a route
//! fails here, by name. The driver is in `route/`.

mod route;

use idaptik_core::scenario::common::ExtractMethod;
use idaptik_core::scenario::rooftop::ghost_lobby_rooftop;
use route::Route;

// --- the routes -------------------------------------------------------------------

#[test]
fn rope_pick_the_lock_take_the_note_out_of_the_service_exit() {
    let mut r = Route::new(ghost_lobby_rooftop());
    r.hacker_on_the_bridge();
    r.abseil();
    r.pick_the_front_door();
    r.take_the_note();
    r.leave_by_the_service_exit();
    r.assert_got_out(ExtractMethod::ServiceExit);
    assert!(r.sim.state().player.has_note);
    assert!(
        !r.kitchen_lit_by_a_wire(),
        "a picked lock never opens the door, so the entry light never flips"
    );
}

#[test]
fn rope_the_hacker_opens_the_front_door_and_the_kitchen_lights_up() {
    let mut r = Route::new(ghost_lobby_rooftop());
    r.hacker_on_the_bridge();
    r.abseil();
    // No picking: walk at the door and let the hacker hold it.
    r.take_the_note();
    assert!(
        r.kitchen_lit_by_a_wire(),
        "opening the front door flips the entry light"
    );
    r.leave_by_the_service_exit();
    r.assert_got_out(ExtractMethod::ServiceExit);
}

#[test]
fn hatch_into_the_laundry_and_down_the_chute() {
    let mut r = Route::new(ghost_lobby_rooftop());
    r.hacker_on_the_bridge();
    r.drop_through_the_hatch();
    r.leave_by_the_chute();
    r.assert_got_out(ExtractMethod::LaundryChute);
}

#[test]
fn hatch_fetch_the_note_and_back_out_through_the_service_exit() {
    let mut r = Route::new(ghost_lobby_rooftop());
    r.hacker_on_the_bridge();
    r.drop_through_the_hatch();
    r.take_the_note();
    r.leave_by_the_service_exit();
    r.assert_got_out(ExtractMethod::ServiceExit);
    assert!(r.sim.state().player.has_note);
}

#[test]
fn two_roles_can_cross_d1_and_take_the_canonical_service_exit_with_or_without_the_lead() {
    use idaptik_core::scenario::event::{CrossingCause, Event};
    use idaptik_core::scenario::ghost_lobby::ghost_lobby;
    for with_lead in [false, true] {
        let mut r = Route::with_seed(ghost_lobby(), 987654);
        r.hacker_on_the_bridge();
        if with_lead {
            r.take_the_note();
        }
        r.leave_by_the_service_exit();
        r.assert_got_out(ExtractMethod::ServiceExit);
        assert!(r.events.iter().any(|e| matches!(e,
            Event::FieldAgentCrossedDoor { door, via: CrossingCause::Movement } if door.as_str() == "D1")));
        assert!(r.events.contains(&Event::FieldAgentExited {
            method: ExtractMethod::ServiceExit,
            with_lead
        }));
        assert_eq!(r.sim.state().player.has_note, with_lead);
    }
}
