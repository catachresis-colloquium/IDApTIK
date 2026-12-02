//! The deck's camera-feed window: a tapped camera's picture.
//!
//! The sim decides what may be watched and charges for it
//! (`Command::Feed`, `ScreenView::feed`); this draws it. The window is a
//! camera of its own, framed on the tapped camera's view cone in the scene —
//! so it shows **everything** in the cone, in the game's own art, exactly as
//! the floor is drawn — with its viewport in the upper right of the deck. A
//! dark room shows black, a camera with no power shows no signal, and a
//! caption says which camera and what it costs.
//!
//! Select a camera on the deck's schematic, then `F` (or the card's feed
//! button) to tap it; again to close it.

use bevy::camera::{ClearColorConfig, ScalingMode, Viewport};
use bevy::prelude::*;
use idaptik_core::scenario::command::Command;
use idaptik_core::scenario::console::{FEED_BANDWIDTH_PER_S, FeedSignal, FeedView, ScreenKind};
use idaptik_core::scenario::signal::sim::Seat;

use crate::driver::{CommandQueue, SimState};
use crate::palette::PHOSPHOR;
use crate::scene::{CEILING_Y, SceneMap};
use crate::screen::{DeckSelection, Screen, current_view};
use crate::seats::Seats;

/// The window's share of the deck's width, and its inset from the corner.
const FEED_SHARE: f32 = 0.4;
const FEED_INSET: f32 = 10.0;
/// Room left above and below the room in the picture, canvas units.
const FEED_MARGIN: f64 = 12.0;

/// The feed's own camera.
#[derive(Component)]
pub struct FeedCam;

/// The window's frame and caption (UI): its black glass shows when there is
/// no picture.
#[derive(Component)]
pub struct FeedFrame;

/// The caption under the frame.
#[derive(Component)]
pub struct FeedCaption;

/// The camera index a schematic device is, if it is a camera.
pub fn camera_index(kind: ScreenKind, node: &str) -> Option<u16> {
    (kind == ScreenKind::Camera)
        .then(|| node.strip_prefix("cam-")?.parse().ok())
        .flatten()
}

/// The command that taps camera `camera`, or closes it if it is the one
/// already open.
pub fn feed_toggle(open: Option<usize>, camera: u16) -> Command {
    Command::Feed {
        by: Seat::Hacker,
        camera: (open != Some(usize::from(camera))).then_some(camera),
    }
}

/// Spawn the feed camera (idle until a feed is open) and its frame.
pub fn setup_feed(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        FeedCam,
        Camera {
            // Over the deck, under the UI.
            order: 3,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..Default::default()
        },
        Projection::Orthographic(OrthographicProjection::default_2d()),
    ));
    let absolute = || Node {
        position_type: PositionType::Absolute,
        display: Display::None,
        ..Default::default()
    };
    commands.spawn((
        FeedFrame,
        Node {
            border: UiRect::all(Val::Px(2.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..absolute()
        },
        BorderColor::all(PHOSPHOR),
        BackgroundColor(Color::NONE),
        children![(
            Text::new(""),
            TextFont::from_font_size(16.0),
            TextColor(PHOSPHOR),
        )],
    ));
    commands.spawn((
        FeedCaption,
        absolute(),
        Text::new(""),
        TextFont::from_font_size(14.0),
        TextColor(PHOSPHOR),
    ));
}

/// The feed window's rectangle in the deck, for a picture `aspect` wide per
/// unit high: the upper right, inset, no taller than half the deck.
pub fn feed_rect(deck: Rect, aspect: f32) -> Rect {
    let mut w = deck.width() * FEED_SHARE;
    let mut h = w / aspect.max(0.1);
    let max_h = deck.height() * 0.5;
    if h > max_h {
        h = max_h;
        w = h * aspect;
    }
    let min = Vec2::new(deck.max.x - FEED_INSET - w, deck.min.y + FEED_INSET);
    Rect::from_corners(min, min + Vec2::new(w, h))
}

/// The world rectangle a feed's picture covers: the cone's stretch of floor,
/// ceiling to floor.
pub fn feed_world(map: &SceneMap, floor: f64, feed: &FeedView) -> Rect {
    Rect::from_corners(
        map.at(feed.lo, CEILING_Y - FEED_MARGIN),
        map.at(feed.hi, floor + FEED_MARGIN),
    )
}

type FrameNodes<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Node,
        &'static mut BackgroundColor,
        &'static Children,
    ),
    (With<FeedFrame>, Without<FeedCaption>),
>;

type CaptionNode<'w, 's> =
    Query<'w, 's, (&'static mut Node, &'static mut Text), (With<FeedCaption>, Without<FeedFrame>)>;

/// Frame the feed camera on the cone and place the window on the deck.
#[allow(clippy::too_many_arguments)]
pub fn update_feed(
    sim: Res<SimState>,
    screen: Res<Screen>,
    seats: Option<Res<Seats>>,
    map: Res<SceneMap>,
    windows: Query<&Window>,
    mut cams: Query<(&mut Camera, &mut Transform, &mut Projection), With<FeedCam>>,
    mut frame: FrameNodes,
    mut caption: CaptionNode,
    mut glass_text: Query<&mut Text, (Without<FeedCaption>, Without<FeedFrame>)>,
) {
    let Ok((mut camera, mut transform, mut projection)) = cams.single_mut() else {
        return;
    };
    let deck = seats.as_ref().and_then(|s| s.panes.deck);
    let feed = current_view(&sim, &screen, Seat::Hacker).and_then(|v| v.feed);
    let (Some(deck), Some(feed), Ok(window)) = (deck, feed, windows.single()) else {
        camera.is_active = false;
        for (mut node, ..) in &mut frame {
            node.display = Display::None;
        }
        for (mut node, _) in &mut caption {
            node.display = Display::None;
        }
        return;
    };

    let world = feed_world(&map, sim.sim.definition().world.floor, &feed);
    let rect = feed_rect(deck, world.width() / world.height().max(1.0));
    let live = feed.signal == FeedSignal::Live;

    // The picture: only when there is one.
    let scale = window.scale_factor();
    let min = (rect.min * scale).round();
    let size = (rect.size() * scale).round();
    camera.is_active = live && size.x >= 1.0 && size.y >= 1.0;
    if camera.is_active {
        camera.viewport = Some(Viewport {
            physical_position: UVec2::new(min.x as u32, min.y as u32),
            physical_size: UVec2::new(size.x as u32, size.y as u32),
            ..Default::default()
        });
        transform.translation = world.center().extend(transform.translation.z);
        if let Projection::Orthographic(ortho) = &mut *projection {
            ortho.scaling_mode = ScalingMode::Fixed {
                width: world.width(),
                height: world.height(),
            };
            ortho.scale = 1.0;
        }
    }

    let place = |node: &mut Node, r: Rect| {
        node.display = Display::Flex;
        node.left = Val::Px(r.min.x);
        node.top = Val::Px(r.min.y);
        node.width = Val::Px(r.width());
        node.height = Val::Px(r.height());
    };
    for (mut node, mut bg, children) in &mut frame {
        place(&mut node, rect.inflate(2.0));
        // No picture: the glass is black, and says why.
        bg.0 = if live { Color::NONE } else { Color::BLACK };
        let why = match feed.signal {
            FeedSignal::Live => "",
            FeedSignal::Dark => "DARK",
            FeedSignal::NoSignal => "NO SIGNAL",
        };
        for child in children.iter() {
            if let Ok(mut t) = glass_text.get_mut(child)
                && t.0 != why
            {
                t.0 = why.to_owned();
            }
        }
    }
    for (mut node, mut text) in &mut caption {
        place(
            &mut node,
            Rect::from_corners(
                Vec2::new(rect.min.x, rect.max.y + 4.0),
                Vec2::new(rect.max.x, rect.max.y + 22.0),
            ),
        );
        let line = format!(
            "{}  {}   -{FEED_BANDWIDTH_PER_S:.0} bw/s   F close",
            feed.label.to_uppercase(),
            feed.room.as_str().to_uppercase(),
        );
        if text.0 != line {
            text.0 = line;
        }
    }
}

/// `F` on the deck taps the selected camera, or closes its feed.
pub fn feed_keys(
    keys: Res<ButtonInput<KeyCode>>,
    sim: Res<SimState>,
    screen: Res<Screen>,
    selection: Res<DeckSelection>,
    mut queue: ResMut<CommandQueue>,
) {
    if !keys.just_pressed(KeyCode::KeyF) || !screen.on(Seat::Hacker) {
        return;
    }
    let open = sim.sim.state().feeds.of(Seat::Hacker);
    let selected = current_view(&sim, &screen, Seat::Hacker).and_then(|v| {
        let node = selection.0.as_deref()?;
        let d = v.devices.iter().find(|d| d.node == node)?;
        camera_index(d.kind, &d.node)
    });
    match (selected, open) {
        (Some(camera), _) => queue.push(feed_toggle(open, camera)),
        // Nothing selected: F closes whatever is open.
        (None, Some(_)) => queue.push(Command::Feed {
            by: Seat::Hacker,
            camera: None,
        }),
        (None, None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cameras_have_a_feed() {
        assert_eq!(camera_index(ScreenKind::Camera, "cam-2"), Some(2));
        assert_eq!(camera_index(ScreenKind::Door, "cam-2"), None);
        assert_eq!(camera_index(ScreenKind::Camera, "door-d1"), None);
    }

    #[test]
    fn tapping_the_open_camera_closes_it_and_another_switches() {
        let cmd = |c: Option<u16>| Command::Feed {
            by: Seat::Hacker,
            camera: c,
        };
        assert_eq!(feed_toggle(None, 1), cmd(Some(1)));
        assert_eq!(feed_toggle(Some(1), 1), cmd(None));
        assert_eq!(feed_toggle(Some(0), 1), cmd(Some(1)));
    }

    #[test]
    fn the_window_sits_in_the_decks_upper_right_and_keeps_its_aspect() {
        let deck = Rect::new(100.0, 50.0, 900.0, 450.0);
        let r = feed_rect(deck, 2.0);
        assert!(deck.contains(r.min) && deck.contains(r.max));
        assert!((r.width() / r.height() - 2.0).abs() < 1e-3);
        assert!(r.max.x > deck.center().x && r.min.y < deck.center().y);
        // A tall picture is held to half the deck's height.
        let tall = feed_rect(deck, 0.2);
        assert!(tall.height() <= deck.height() * 0.5 + 1e-3);
    }
}
