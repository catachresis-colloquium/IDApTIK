//! Consoles: using one, and what its screen shows whom. The hacker has total
//! system knowledge and zero eyes — a screen shows systems within reach, and
//! people only as fixes the building logged.

use idaptik_core::scenario::command::{Button, Command, PivotTarget, RunConfig, fold};
use idaptik_core::scenario::console::{ScreenKind, ScreenView};
use idaptik_core::scenario::event::Event;
use idaptik_core::scenario::ghost_lobby::ghost_lobby;
use idaptik_core::scenario::signal::ghost_lobby_wiring::ghost_lobby_wired;
use idaptik_core::scenario::signal::sim::Seat;
use idaptik_core::scenario::tuning::ActionKind;
use idaptik_core::scenario::{Buttons, GhostLobbySim};

fn wired() -> GhostLobbySim {
    GhostLobbySim::new(ghost_lobby_wired(), RunConfig::standard(), 123456).expect("valid")
}

fn tick(sim: &mut GhostLobbySim, held: &mut Buttons, cmds: &[Command]) -> Vec<Event> {
    sim.tick(&fold(cmds, held))
}

fn deck(sim: &GhostLobbySim) -> ScreenView {
    sim.screen_view("van-deck", Seat::Hacker)
        .expect("the van has a deck")
}

#[test]
fn the_canonical_floor_has_no_consoles_and_logs_nothing() {
    let mut sim = GhostLobbySim::new(ghost_lobby(), RunConfig::standard(), 1).expect("valid");
    let mut held = Buttons::default();
    for _ in 0..600 {
        tick(&mut sim, &mut held, &[]);
    }
    assert!(sim.screen_view("van-deck", Seat::Hacker).is_none());
    assert!(sim.state().intel.is_empty());
}

#[test]
fn cold_from_the_van_the_deck_shows_no_building() {
    let sim = wired();
    let view = deck(&sim);
    assert!(view.devices.is_empty(), "{:?}", view.devices);
    assert!(view.infiltrator.is_none());
    assert_eq!(view.rooms.len(), 5, "the floor plan is public knowledge");
}

#[test]
fn pivoting_onto_the_bridge_brings_the_floor_onto_the_screen() {
    let mut sim = wired();
    let mut held = Buttons::default();
    tick(
        &mut sim,
        &mut held,
        &[Command::Pivot {
            target: PivotTarget::Bridge,
        }],
    );
    let view = deck(&sim);
    let kinds = |k: ScreenKind| view.devices.iter().filter(|d| d.kind == k).count();
    assert_eq!(kinds(ScreenKind::Door), 4);
    assert_eq!(kinds(ScreenKind::Light), 5);
    assert_eq!(kinds(ScreenKind::Camera), 3);
    assert!(view.devices.iter().all(|d| d.actionable), "the deck acts");
    let d1 = view
        .devices
        .iter()
        .find(|d| d.node == "door-d1")
        .expect("door-d1");
    assert_eq!(d1.status, "SHUT");
}

#[test]
fn a_routed_door_reads_as_routing_on_the_screen() {
    let mut sim = wired();
    let mut held = Buttons::default();
    tick(
        &mut sim,
        &mut held,
        &[
            Command::Pivot {
                target: PivotTarget::Bridge,
            },
            Command::Uplink {
                kind: ActionKind::Door,
            },
        ],
    );
    let view = deck(&sim);
    let d1 = view
        .devices
        .iter()
        .find(|d| d.node == "door-d1")
        .expect("door-d1");
    assert!(
        d1.status.starts_with("ROUTING") || d1.status.starts_with("OPEN"),
        "{}",
        d1.status
    );
}

#[test]
fn a_door_passage_becomes_a_fix_that_blurs_with_time() {
    let mut sim = wired();
    let mut held = Buttons::default();
    // Pivot, walk right, keep routing the door until through into the hall.
    for t in 0..(30 * 60) {
        let mut cmds = Vec::new();
        if t == 0 {
            cmds.push(Command::Pivot {
                target: PivotTarget::Bridge,
            });
            cmds.push(Command::SetButton {
                button: Button::Right,
                down: true,
            });
        }
        if t % 30 == 10 {
            cmds.push(Command::Uplink {
                kind: ActionKind::Door,
            });
        }
        tick(&mut sim, &mut held, &cmds);
        if sim.state().intel.infiltrator.is_some() {
            break;
        }
    }
    let first = deck(&sim).infiltrator.expect("the deck saw the passage");
    // Stop and wait out of every camera's sight.
    tick(
        &mut sim,
        &mut held,
        &[Command::SetButton {
            button: Button::Right,
            down: false,
        }],
    );
    for _ in 0..120 {
        tick(&mut sim, &mut held, &[]);
    }
    let later = deck(&sim).infiltrator.expect("still known");
    assert!(later.radius >= first.radius, "an old fix is a vaguer fix");
}

#[test]
fn the_office_pc_shows_building_systems_but_no_cameras_and_cannot_act() {
    let sim = wired();
    // Not at a console in the kitchen: interact does nothing console-ish.
    assert!(sim.console_in_reach().is_none());
    let view = sim
        .screen_view("office-pc", Seat::Infiltrator)
        .expect("the office has a PC");
    assert!(
        view.devices.iter().all(|d| !d.actionable),
        "look, don't touch"
    );
    assert!(
        view.devices.iter().all(|d| d.kind != ScreenKind::Camera),
        "the office PC has no camera feeds"
    );
    assert!(view.wiring);
}

#[test]
fn walking_to_the_office_pc_sitting_down_and_standing_up_again() {
    let mut sim = wired();
    let mut held = Buttons::default();
    // Walk right, routing whichever door is nearest, until at the PC.
    let mut arrived = false;
    for t in 0..(90 * 60) {
        let mut cmds = Vec::new();
        if t == 0 {
            cmds.push(Command::Pivot {
                target: PivotTarget::Bridge,
            });
            cmds.push(Command::SetButton {
                button: Button::Right,
                down: true,
            });
        }
        if t % 30 == 10 {
            cmds.push(Command::Uplink {
                kind: ActionKind::Door,
            });
        }
        tick(&mut sim, &mut held, &cmds);
        if sim.console_in_reach().is_some_and(|c| c.id == "office-pc") {
            arrived = true;
            break;
        }
    }
    assert!(arrived, "walked to the office PC");
    let events = tick(
        &mut sim,
        &mut held,
        &[
            Command::SetButton {
                button: Button::Right,
                down: false,
            },
            Command::Interact,
        ],
    );
    assert_eq!(sim.state().using_console.as_deref(), Some("office-pc"));
    assert!(events.contains(&Event::ConsoleUsed {
        console: "office-pc".into(),
        on: true
    }));

    // Seated: walking does nothing.
    let x = sim.state().player.x;
    tick(
        &mut sim,
        &mut held,
        &[Command::SetButton {
            button: Button::Right,
            down: true,
        }],
    );
    for _ in 0..30 {
        tick(&mut sim, &mut held, &[]);
    }
    assert_eq!(sim.state().player.x, x);

    // Interact again stands up, and the held key walks on.
    tick(&mut sim, &mut held, &[Command::Interact]);
    assert!(sim.state().using_console.is_none());
    for _ in 0..30 {
        tick(&mut sim, &mut held, &[]);
    }
    assert!(sim.state().player.x > x);
}

// --- camera feeds ------------------------------------------------------------

fn feed(by: Seat, camera: Option<u16>) -> Command {
    Command::Feed { by, camera }
}

fn on_the_bridge() -> (GhostLobbySim, Buttons) {
    let mut sim = wired();
    let mut held = Buttons::default();
    tick(
        &mut sim,
        &mut held,
        &[Command::Pivot {
            target: PivotTarget::Bridge,
        }],
    );
    (sim, held)
}

#[test]
fn a_feed_out_of_reach_is_refused() {
    use idaptik_core::scenario::console::FeedDeny;
    let mut sim = wired();
    let mut held = Buttons::default();
    let events = tick(&mut sim, &mut held, &[feed(Seat::Hacker, Some(0))]);
    assert!(
        events.contains(&Event::FeedDenied {
            by: Seat::Hacker,
            why: FeedDeny::OutOfReach
        }),
        "{events:?}"
    );
    assert!(deck(&sim).feed.is_none());
}

#[test]
fn a_tapped_feed_shows_on_the_deck_and_drains_bandwidth() {
    use idaptik_core::scenario::console::FeedSignal;
    let (mut sim, mut held) = on_the_bridge();
    let events = tick(&mut sim, &mut held, &[feed(Seat::Hacker, Some(1))]);
    assert!(events.contains(&Event::FeedOpened {
        by: Seat::Hacker,
        camera: 1
    }));
    let view = deck(&sim).feed.expect("the feed is on the deck");
    assert_eq!(view.camera, 1);
    assert_eq!(view.room.as_str(), "office");
    assert_eq!(view.signal, FeedSignal::Live);
    assert!(view.lo < view.hi);

    // Watching costs more than the link makes back.
    let before = sim.state().bandwidth;
    for _ in 0..120 {
        tick(&mut sim, &mut held, &[]);
    }
    assert!(sim.state().bandwidth < before, "the feed drains the link");

    // Closing it stops the drain and clears the window.
    let events = tick(&mut sim, &mut held, &[feed(Seat::Hacker, None)]);
    assert!(events.iter().any(|e| matches!(e, Event::FeedClosed { .. })));
    assert!(deck(&sim).feed.is_none());
}

#[test]
fn a_feed_closes_itself_when_the_bandwidth_runs_out() {
    use idaptik_core::scenario::console::FeedEnd;
    let (mut sim, mut held) = on_the_bridge();
    tick(&mut sim, &mut held, &[feed(Seat::Hacker, Some(0))]);
    let mut closed = None;
    for _ in 0..(60 * 120) {
        let events = tick(&mut sim, &mut held, &[]);
        if let Some(Event::FeedClosed { why, .. }) = events
            .iter()
            .find(|e| matches!(e, Event::FeedClosed { .. }))
        {
            closed = Some(*why);
            break;
        }
    }
    assert_eq!(closed, Some(FeedEnd::NoBandwidth));
    assert!(sim.state().feeds.is_empty());
}

#[test]
fn opening_another_feed_closes_the_first() {
    let (mut sim, mut held) = on_the_bridge();
    tick(&mut sim, &mut held, &[feed(Seat::Hacker, Some(0))]);
    let events = tick(&mut sim, &mut held, &[feed(Seat::Hacker, Some(1))]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::FeedClosed { camera: 0, .. }))
    );
    assert_eq!(sim.state().feeds.of(Seat::Hacker), Some(1));
}

#[test]
fn the_office_pc_cannot_show_feeds() {
    use idaptik_core::scenario::console::FeedDeny;
    let mut sim = wired();
    let mut held = Buttons::default();
    // Not at any console.
    let events = tick(&mut sim, &mut held, &[feed(Seat::Infiltrator, Some(0))]);
    assert!(events.contains(&Event::FeedDenied {
        by: Seat::Infiltrator,
        why: FeedDeny::NoScreen
    }));
}

// --- what the deck shows of the security installation -------------------------

#[test]
fn the_deck_lists_the_hidden_sensors_once_it_reaches_security() {
    let mut sim = GhostLobbySim::new(
        idaptik_core::scenario::rooftop::ghost_lobby_rooftop(),
        RunConfig::standard(),
        123456,
    )
    .expect("valid");
    let mut held = Buttons::default();
    assert!(
        deck(&sim)
            .devices
            .iter()
            .all(|d| d.kind != ScreenKind::Sensor),
        "cold from the van"
    );
    tick(
        &mut sim,
        &mut held,
        &[Command::Pivot {
            target: PivotTarget::Bridge,
        }],
    );
    let view = deck(&sim);
    let sensors: Vec<_> = view
        .devices
        .iter()
        .filter(|d| d.kind == ScreenKind::Sensor)
        .collect();
    assert_eq!(sensors.len(), 3, "{sensors:?}");
    for s in &sensors {
        assert!(s.hidden, "{} has no panel", s.node);
        assert!(s.status == "CLEAR" || s.status == "OCCUPIED");
    }
    // Ordinary fixtures have panels.
    assert!(
        view.devices
            .iter()
            .filter(|d| d.kind == ScreenKind::Door)
            .all(|d| !d.hidden)
    );
}

#[test]
fn every_device_kind_says_what_it_does_in_one_line() {
    use idaptik_core::scenario::signal::SignalKind;
    for k in [
        SignalKind::Door,
        SignalKind::Light,
        SignalKind::Vacuum,
        SignalKind::Camera,
        SignalKind::Sensor,
    ] {
        let s = k.summary();
        assert!(!s.is_empty() && !s.contains('\n'), "{k:?}");
    }
}
