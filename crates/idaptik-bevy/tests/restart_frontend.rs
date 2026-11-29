//! Regression: restarting a run restarts the frontend with it. The hacker's
//! deck used to stay up across `R` while the restarted sim had dropped the
//! bridge login, so the wiring vanished until the deck was toggled with `H`.
//! A restart must leave every per-run frontend resource as a fresh launch
//! does.

use bevy::prelude::*;
use idaptik_bevy::driver::{CommandQueue, SimDriverPlugin, SimState};
use idaptik_bevy::net_view::{AppMode, NetViewDrag};
use idaptik_bevy::screen::{DeckSelection, Phase, Screen, SeatScreen};
use idaptik_bevy::seats::{Seats, View};
use idaptik_bevy::wiring::Wiring;
use idaptik_core::RunConfig;
use idaptik_core::scenario::command::Command;
use idaptik_core::scenario::signal::sim::Seat;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::state::app::StatesPlugin)
        .add_plugins(SimDriverPlugin {
            cfg: RunConfig::standard(),
            seed: 123456,
            wired: true,
            floor: None,
        })
        .init_state::<AppMode>()
        .init_resource::<NetViewDrag>()
        .init_resource::<Wiring>()
        .init_resource::<Screen>()
        .init_resource::<DeckSelection>()
        .insert_resource(Seats::new())
        .add_systems(Update, idaptik_bevy::restart_frontend);
    app
}

/// Mess up everything a player can change in the frontend during a run.
fn play_a_while(world: &mut World) {
    world.resource_mut::<Screen>().hacker = SeatScreen {
        console: Some("deck".into()),
        phase: Phase::On,
    };
    let mut wiring = world.resource_mut::<Wiring>();
    wiring.shown = true;
    wiring.seat = Seat::Hacker;
    world.resource_mut::<DeckSelection>().0 = Some("D0".into());
    world.resource_mut::<Seats>().view = View::Van;
    world
        .resource_mut::<NextState<AppMode>>()
        .set(AppMode::NetView);
}

#[test]
fn restart_puts_the_frontend_back_as_launched() {
    let mut app = app();
    app.update();
    play_a_while(app.world_mut());
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppMode>>().get(),
        AppMode::NetView
    );

    // Nothing resets without a restart.
    app.update();
    assert!(app.world().resource::<Screen>().on(Seat::Hacker));

    app.world_mut()
        .resource_mut::<CommandQueue>()
        .push(Command::Restart);
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(app.world().resource::<SimState>().restarts, 1);
    app.update();
    app.update(); // the state transition lands on the frame after it is set

    let world = app.world();
    let screen = world.resource::<Screen>();
    assert!(!screen.on(Seat::Hacker), "the deck goes down");
    assert!(screen.hacker.console.is_none());
    assert!(screen.infiltrator.console.is_none());
    let wiring = world.resource::<Wiring>();
    assert!(!wiring.shown);
    assert!(wiring.drag.is_none());
    assert_eq!(world.resource::<DeckSelection>().0, None);
    assert_eq!(world.resource::<Seats>().view, View::Both);
    assert_eq!(
        *world.resource::<State<AppMode>>().get(),
        AppMode::GhostLobby
    );
}
