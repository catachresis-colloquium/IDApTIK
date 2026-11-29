//! Regression: graphical netplay must install the actual scene, not merely a
//! network-status overlay in an otherwise empty Bevy window.

use bevy::ecs::schedule::Schedules;
use bevy::prelude::*;
use idaptik_bevy::FrontendRenderPlugin;
use idaptik_bevy::driver::SimDriverPlugin;
use idaptik_bevy::hud::StatusText;
use idaptik_bevy::scene::PlayerMarker;
use idaptik_core::RunConfig;

#[test]
fn shared_renderer_spawns_camera_player_and_hud() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::state::app::StatesPlugin)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<ColorMaterial>>()
        .init_resource::<Assets<Image>>()
        .add_plugins(SimDriverPlugin {
            cfg: RunConfig::standard(),
            seed: 123456,
            wired: true,
            floor: None,
        })
        .add_plugins(FrontendRenderPlugin);

    app.world_mut().run_schedule(Startup);

    // Initialize the complete renderer schedule without executing it. System
    // initialization is where Bevy rejects overlapping mutable queries; a
    // headless app intentionally lacks several window/render resources needed
    // to execute every presentation system.
    let mut update = app
        .world_mut()
        .resource_mut::<Schedules>()
        .remove(Update)
        .expect("Update schedule must exist");
    update
        .initialize(app.world_mut())
        .expect("renderer schedule must initialize without conflicting queries");
    app.world_mut().resource_mut::<Schedules>().insert(update);

    let world = app.world_mut();
    let cameras = world.query::<&Camera2d>().iter(world).count();
    let players = world.query::<&PlayerMarker>().iter(world).count();
    let status_lines = world.query::<&StatusText>().iter(world).count();

    // One per seat, the hacker's deck layer and the UI camera.
    assert_eq!(cameras, 4);
    assert_eq!(players, 1);
    assert_eq!(status_lines, 1);
}

#[test]
fn local_play_schedule_has_no_conflicting_queries() {
    // The local frontend (deck, wiring, feeds) on top of the renderer: Bevy
    // rejects overlapping mutable queries when a schedule initializes.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::state::app::StatesPlugin)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<ColorMaterial>>()
        .init_resource::<Assets<Image>>()
        .add_plugins(SimDriverPlugin {
            cfg: RunConfig::standard(),
            seed: 123456,
            wired: true,
            floor: None,
        })
        .add_plugins(idaptik_bevy::FrontendPlugin);
    let mut update = app
        .world_mut()
        .resource_mut::<Schedules>()
        .remove(Update)
        .expect("Update schedule must exist");
    update
        .initialize(app.world_mut())
        .expect("local frontend schedule must initialize without conflicting queries");
}

#[test]
fn the_generated_two_storey_building_draws_its_lift() {
    use idaptik_bevy::scene::{LiftCarMarker, LiftDoorMarker};
    let json = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/ums/two-storey.idaptik-package.json"
    ))
    .expect("the generated package is checked in");
    let loaded = idaptik_core::package::load_package(&json).expect("the game plays it");
    let floor =
        idaptik_core::scenario::signal::ghost_lobby_wiring::ready_to_play(loaded.package.scenario);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::state::app::StatesPlugin)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<ColorMaterial>>()
        .init_resource::<Assets<Image>>()
        .add_plugins(SimDriverPlugin {
            cfg: RunConfig::standard(),
            seed: 123456,
            wired: true,
            floor: Some(floor),
        })
        .add_plugins(FrontendRenderPlugin);
    app.world_mut().run_schedule(Startup);
    let world = app.world_mut();
    assert_eq!(world.query::<&LiftCarMarker>().iter(world).count(), 1);
    assert_eq!(
        world.query::<&LiftDoorMarker>().iter(world).count(),
        2,
        "landing doors at both stops"
    );
}
