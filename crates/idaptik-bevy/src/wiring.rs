//! The wiring overlay: the floor's signal network (ADR-0012), drawn on a
//! console's screen and re-wired with the mouse.
//!
//! Wiring is screen work. It is drawn on the schematic of a console that can
//! show it (`C` while a screen is on), never floating over the infiltrator's
//! world — art rule 5. The mouse wires as the seat whose screen it is over
//! (`B` chooses which seats are on screen). Both seats wire alike: what they
//! can touch depends on where they act from, not on who they are.
//!
//! Every device has one output (right of it) and at most one input (left of
//! it). Drag from an output to an input to lay a wire; dropping onto a taken
//! input, or dragging from a taken output, replaces the wire that was there.
//! Right-click a wire to cut it — the building's own wires too. Every gesture
//! becomes a `Command::Signal` in the same queue the keyboard fills; nothing
//! here decides anything.
//!
//! Colour follows the storyboard's seat law: everything is drawn in the seat's
//! colour, and a wire carrying a signal is drawn bright. The building's own
//! wires — the floor's installed wiring — are grey, so it is plain what was
//! there before anyone touched it. Devices the seat cannot touch are dimmed,
//! and a hidden device (no panel on the floor) wears a faint second frame.
//! Hover a device for what it does. A room whose wired lights are off is shaded
//! whether or not the overlay is open — that is a fact about the world, not
//! about the wiring.

use bevy::prelude::*;
use idaptik_core::scenario::GhostLobbySim;
use idaptik_core::scenario::command::Command;
use idaptik_core::scenario::floor_graph::{
    camera_node_id, door_node_id, lift_node_id, light_node_id,
};
use idaptik_core::scenario::signal::SignalKind;
use idaptik_core::scenario::signal::sim::{Access, Seat, SignalIndex, SignalOp};

use crate::driver::{CommandQueue, SimState};
use crate::scene::{CEILING_Y, GhostLobbySceneMarker, SceneMap};
use crate::screen::{Place, Screen, ScreenMap};

use crate::palette::{PHOSPHOR, SIGNAL};

/// The building's own wiring, idle and carrying a signal.
const BUILDING_WIRE: Color = Color::srgba(0.55, 0.57, 0.62, 0.7);
const BUILDING_WIRE_HIGH: Color = Color::srgb(0.85, 0.86, 0.9);

/// The seat law: the hacker wires in phosphor, the infiltrator in signal yellow.
fn seat_tone(seat: Seat) -> Color {
    match seat {
        Seat::Hacker => PHOSPHOR,
        Seat::Infiltrator => SIGNAL,
    }
}

/// Port marker radius, and how close a click must land to hit one.
pub const PORT_R: f32 = 5.0;
pub const PORT_HIT: f32 = 10.0;
/// How close a right-click must land to a wire to hit it.
pub const WIRE_HIT: f32 = 7.0;
/// Horizontal offset of a device's ports from its anchor.
const PORT_SIDE: f32 = 16.0;

/// Overlay state: shown or not, the seat played (with both seats on screen,
/// the one under the cursor), and a drag in progress.
#[derive(Resource)]
pub struct Wiring {
    pub shown: bool,
    pub seat: Seat,
    /// The device whose output a drag started from, and on whose screen.
    pub drag: Option<(usize, Seat)>,
}

impl Default for Wiring {
    fn default() -> Self {
        Self {
            shown: false,
            seat: Seat::Infiltrator,
            drag: None,
        }
    }
}

/// One device's place on screen and where its ports sit.
#[derive(Debug, Clone)]
pub struct DeviceLayout {
    pub index: usize,
    pub anchor: Vec2,
    /// Its output port.
    pub out: Vec2,
    /// Its input port, if the kind has one.
    pub input: Option<Vec2>,
}

/// Where device `i` stands, in canvas coordinates (x right, y down). Fixtures
/// sit on the same rows the screen draws them on (see
/// [`crate::screen::device_row`]), so the ports wrap the screen's own device
/// squares; a sensor sits on its row over the middle of the room it watches.
fn canvas_anchor(sim: &GhostLobbySim, i: usize) -> Option<(f64, f64)> {
    use crate::screen::device_row;
    use idaptik_core::scenario::console::ScreenKind;
    let def = sim.definition();
    let net = def.signal.as_ref()?;
    let d = net.devices.get(i)?;
    let s = sim.state();
    let node = d.node.as_deref();
    let floor = def.world.floor;
    let row = |k: ScreenKind| device_row(k, floor).0;
    match d.kind {
        SignalKind::Door => def
            .doors
            .iter()
            .find(|door| Some(door_node_id(door.id.clone()).as_str()) == node)
            .map(|door| (door.x, row(ScreenKind::Door))),
        SignalKind::Camera => def
            .cameras
            .iter()
            .enumerate()
            .find(|(k, _)| Some(camera_node_id(*k).as_str()) == node)
            .map(|(_, cam)| (cam.x, row(ScreenKind::Camera))),
        SignalKind::Light => def
            .rooms
            .iter()
            .find(|r| Some(light_node_id(r.id.as_str()).as_str()) == node)
            .map(|r| (r.x + r.w * 0.5, row(ScreenKind::Light))),
        SignalKind::Vacuum => Some((s.vacuum.x, row(ScreenKind::Vacuum))),
        SignalKind::Lift => def
            .lifts
            .iter()
            .find(|l| Some(lift_node_id(&l.id).as_str()) == node)
            .and_then(|l| l.stops.first())
            .map(|stop| (stop.x, row(ScreenKind::Lift))),
        SignalKind::Sensor => def
            .rooms
            .iter()
            .find(|r| d.room.as_deref() == Some(r.id.as_str()))
            .map(|r| (r.x + r.w * 0.5, row(ScreenKind::Sensor))),
    }
}

/// Whether the screen already labels device `i` itself (it labels every kind
/// it lists).
fn screen_labels(_kind: SignalKind) -> bool {
    true
}

/// Whether `link` is part of the floor's installed wiring.
pub fn is_building_wire(
    net: &idaptik_core::scenario::signal::SignalNetworkDef,
    link: &idaptik_core::scenario::signal::LinkDef,
) -> bool {
    net.links.contains(link)
}

/// The device whose marker is nearest `at`, within reach of a hover.
pub fn device_near(layouts: &[DeviceLayout], at: Vec2) -> Option<usize> {
    layouts
        .iter()
        .map(|l| (l.index, l.anchor.distance(at)))
        .filter(|(_, d)| *d <= PORT_HIT * 1.5)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Every signal device's on-screen layout, in definition order.
pub fn layout(sim: &GhostLobbySim, map: &impl Place) -> Vec<DeviceLayout> {
    let Some(net) = sim.definition().signal.as_ref() else {
        return Vec::new();
    };
    net.devices
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let (x, y) = canvas_anchor(sim, i)?;
            let anchor = map.place(x, y);
            Some(DeviceLayout {
                index: i,
                anchor,
                out: anchor + Vec2::new(PORT_SIDE, 0.0),
                input: d.kind.input().map(|_| anchor + Vec2::new(-PORT_SIDE, 0.0)),
            })
        })
        .collect()
}

/// The device whose output port is nearest `at`, within [`PORT_HIT`].
pub fn out_port_at(layouts: &[DeviceLayout], at: Vec2) -> Option<usize> {
    nearest(layouts.iter().map(|l| (l.index, l.out)), at)
}

/// The device whose input port is nearest `at`, within [`PORT_HIT`].
pub fn in_port_at(layouts: &[DeviceLayout], at: Vec2) -> Option<usize> {
    nearest(layouts.iter().filter_map(|l| Some((l.index, l.input?))), at)
}

fn nearest(ports: impl Iterator<Item = (usize, Vec2)>, at: Vec2) -> Option<usize> {
    ports
        .filter(|(_, pos)| pos.distance(at) <= PORT_HIT)
        .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
        .map(|(i, _)| i)
}

/// The two ends of the wire from device `from` to device `to`, if both are
/// laid out.
fn wire_ends(layouts: &[DeviceLayout], from: usize, to: usize) -> Option<(Vec2, Vec2)> {
    let a = layouts.iter().find(|l| l.index == from)?.out;
    let b = layouts.iter().find(|l| l.index == to)?.input?;
    Some((a, b))
}

/// Distance from `p` to the segment `a`–`b`.
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

/// The wire nearest `at` within [`WIRE_HIT`]: its index in the live link list.
pub fn wire_at(sim: &GhostLobbySim, layouts: &[DeviceLayout], at: Vec2) -> Option<usize> {
    let net = sim.definition().signal.as_ref()?;
    let st = sim.state().signal.as_ref()?;
    st.links
        .iter()
        .enumerate()
        .filter_map(|(k, l)| {
            let (a, b) = wire_ends(layouts, net.index_of(&l.from)?, net.index_of(&l.to)?)?;
            Some((k, segment_distance(at, a, b)))
        })
        .filter(|(_, d)| *d <= WIRE_HIT)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

fn seat_can(access: &Access, seat: Seat, id: &idaptik_core::scenario::ids::SignalId) -> bool {
    access.can(seat, id)
}

//## Input

/// `C` shows/hides the wiring on a screen that can show it. Runs in local
/// play only.
pub fn wiring_keys(
    keys: Res<ButtonInput<KeyCode>>,
    sim: Res<SimState>,
    screen: Res<Screen>,
    mut wiring: ResMut<Wiring>,
) {
    let can_wire = !wiring_seats(&sim, &screen).is_empty();
    if !can_wire {
        wiring.shown = false;
        wiring.drag = None;
    } else if keys.just_pressed(KeyCode::KeyC) {
        wiring.shown = !wiring.shown;
        wiring.drag = None;
    }
}

/// The seats whose screen is on and shows the wiring.
pub fn wiring_seats(sim: &SimState, screen: &Screen) -> Vec<Seat> {
    [Seat::Infiltrator, Seat::Hacker]
        .into_iter()
        .filter(|s| crate::screen::current_view(sim, screen, *s).is_some_and(|v| v.wiring))
        .collect()
}

/// The window and the cameras that show screens: which seat's schematic the
/// cursor is over, and where on it.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Cursor<'w, 's> {
    windows: Query<'w, 's, &'static Window>,
    cameras: Query<
        'w,
        's,
        (
            &'static Camera,
            &'static GlobalTransform,
            Option<&'static crate::seats::SeatCam>,
            Has<crate::seats::DeckCam>,
        ),
    >,
}

impl Cursor<'_, '_> {
    /// The seat whose screen (among `seats`) is under the cursor, and the
    /// cursor's place in that screen's world space.
    fn on_screen(&self, seats: &[Seat]) -> Option<(Seat, Vec2)> {
        let cursor = self.windows.single().ok()?.cursor_position()?;
        self.cameras
            .iter()
            .find_map(|(camera, transform, seat_cam, deck)| {
                // The hacker's screen is the deck layer; the infiltrator's is
                // their own camera, cut to the console's schematic.
                let seat = match (seat_cam, deck) {
                    (_, true) => Seat::Hacker,
                    (Some(crate::seats::SeatCam(Seat::Infiltrator)), false) => Seat::Infiltrator,
                    _ => return None,
                };
                let over = camera.is_active
                    && camera
                        .logical_viewport_rect()
                        .is_some_and(|r| r.contains(cursor));
                if !over || !seats.contains(&seat) {
                    return None;
                }
                let at = camera.viewport_to_world_2d(transform, cursor).ok()?;
                Some((seat, at))
            })
    }
}

/// The wiring HUD line's text and colour.
type HudText<'w, 's> = Query<
    'w,
    's,
    (&'static mut Text, &'static mut TextColor),
    (With<WiringHud>, Without<WiringLabel>),
>;

/// Mouse gestures → `Command::Signal`.
pub fn wiring_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    cursor: Cursor,
    sim: Res<SimState>,
    screen: Res<Screen>,
    mut wiring: ResMut<Wiring>,
    mut queue: ResMut<CommandQueue>,
) {
    // Shown only ever means "on a screen that can wire" (see `wiring_keys`).
    if !wiring.shown {
        return;
    }
    let def = sim.sim.definition();
    let (Some(net), Some(st)) = (def.signal.as_ref(), sim.sim.state().signal.as_ref()) else {
        return;
    };
    let Some((by, at)) = cursor.on_screen(&wiring_seats(&sim, &screen)) else {
        return;
    };
    let layouts = layout(&sim.sim, &ScreenMap::of(def, by));
    let ix = |i: usize| SignalIndex(i as u16);
    let cut = |l: &idaptik_core::scenario::signal::LinkDef| {
        let (from, to) = (net.index_of(&l.from)?, net.index_of(&l.to)?);
        Some(Command::Signal {
            op: SignalOp::Cut {
                by,
                from: ix(from),
                to: ix(to),
            },
        })
    };

    if buttons.just_pressed(MouseButton::Left)
        && let Some(i) = out_port_at(&layouts, at)
    {
        wiring.drag = Some((i, by));
    }
    if buttons.just_released(MouseButton::Left)
        && let Some((from, on)) = wiring.drag.take()
        && on == by
        && let Some(to) = in_port_at(&layouts, at)
    {
        let (from_id, to_id) = (&net.devices[from].id, &net.devices[to].id);
        // Already wired just so: nothing to do.
        if st
            .links
            .iter()
            .any(|l| &l.from == from_id && &l.to == to_id)
        {
            return;
        }
        // One wire out of each output and into each input: the new wire
        // replaces whatever held either end.
        for l in st
            .links
            .iter()
            .filter(|l| &l.from == from_id || &l.to == to_id)
        {
            if let Some(cmd) = cut(l) {
                queue.push(cmd);
            }
        }
        queue.push(Command::Signal {
            op: SignalOp::Wire {
                by,
                from: ix(from),
                to: ix(to),
            },
        });
    }
    if buttons.just_pressed(MouseButton::Right)
        && let Some(k) = wire_at(&sim.sim, &layouts, at)
        && let Some(cmd) = st.links.get(k).and_then(cut)
    {
        queue.push(cmd);
    }
}

//## Drawing

/// Marker: one device's overlay label.
#[derive(Component)]
pub struct WiringLabel(pub usize);

/// Marker: a room's darkness shade.
#[derive(Component)]
pub struct DarkShade(pub String);

/// Marker: the wiring HUD line.
#[derive(Component)]
pub struct WiringHud;

/// Spawn the per-device labels, the room shades and the HUD line.
pub fn setup_wiring(mut commands: Commands, sim: Res<SimState>) {
    let def = sim.sim.definition();
    let map = SceneMap::of(def);
    let room_h = def.world.floor - CEILING_Y;
    for room in &def.rooms {
        commands.spawn((
            GhostLobbySceneMarker,
            DarkShade(room.id.as_str().to_owned()),
            Sprite::from_color(
                Color::srgba(0.0, 0.0, 0.02, 0.62),
                Vec2::new(room.w as f32 - 6.0, room_h as f32),
            ),
            Transform::from_translation(map.box_at(room.x, CEILING_Y, room.w, room_h).extend(1.2)),
            Visibility::Hidden,
        ));
    }
    if let Some(net) = &def.signal {
        for (i, d) in net.devices.iter().enumerate() {
            commands.spawn((
                GhostLobbySceneMarker,
                WiringLabel(i),
                Text2d::new(d.id.as_str().to_owned()),
                TextFont::from_font_size(10.0),
                TextColor(PHOSPHOR),
                Transform::from_xyz(0.0, 0.0, 6.0),
                Visibility::Hidden,
            ));
        }
    }
    commands.spawn((
        GhostLobbySceneMarker,
        WiringHud,
        crate::deck::InPane::hud(None, Some(8.0), Some(12.0), None),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            right: Val::Px(12.0),
            ..Default::default()
        },
        Text::new(""),
        TextFont::from_font_size(12.0),
        TextColor(PHOSPHOR),
    ));
}

/// Keep labels, shades and the HUD line in step with the run.
pub fn sync_wiring(
    sim: Res<SimState>,
    screen: Res<Screen>,
    wiring: Res<Wiring>,
    mut labels: Query<(
        &WiringLabel,
        &mut Transform,
        &mut Visibility,
        &mut Text2d,
        &mut TextColor,
    )>,
    mut shades: Query<(&DarkShade, &mut Visibility), Without<WiringLabel>>,
    mut hud: HudText,
    cursor: Cursor,
) {
    let sim_ref = &sim.sim;
    for (shade, mut vis) in &mut shades {
        *vis = if sim_ref.signal_room_dark(&shade.0) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let Some(net) = sim_ref.definition().signal.as_ref() else {
        return;
    };
    let def = sim_ref.definition();
    // Labels go on one screen: the seat played's, else the other's.
    let can = wiring_seats(&sim, &screen);
    let on = if can.contains(&wiring.seat) {
        wiring.seat
    } else {
        can.first().copied().unwrap_or(wiring.seat)
    };
    let layouts = layout(sim_ref, &ScreenMap::of(def, on));
    let access = sim_ref.signal_access();
    let st = sim_ref.state().signal.as_ref();
    for (label, mut transform, mut vis, mut text, mut color) in &mut labels {
        let Some(l) = layouts.iter().find(|l| l.index == label.0) else {
            continue;
        };
        // The screen labels its own fixtures; the overlay labels the rest.
        *vis = if wiring.shown && !screen_labels(net.devices[label.0].kind) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        transform.translation = (l.anchor + Vec2::new(0.0, 22.0)).extend(9.0);
        let d = &net.devices[label.0];
        text.0 = d.id.as_str().to_owned();
        let tone = seat_tone(on);
        color.0 = if seat_can(&access, on, &d.id) {
            tone
        } else {
            tone.with_alpha(0.22)
        };
    }
    if let Ok((mut text, mut color)) = hud.single_mut() {
        let s = sim_ref.state();
        let laid = st.map(|st| st.links.len()).unwrap_or(0);
        let (seat, badge) = match wiring.seat {
            Seat::Hacker => ("HACKER", PHOSPHOR),
            Seat::Infiltrator => ("INFILTRATOR", SIGNAL),
        };
        color.0 = badge;
        text.0 = if wiring.shown {
            // The device under the cursor, in one line, and its wires.
            let hovered = cursor
                .on_screen(&can)
                .and_then(|(over, at)| {
                    let layouts = layout(sim_ref, &ScreenMap::of(def, over));
                    device_near(&layouts, at)
                })
                .map(|i| describe(net, st, i))
                .unwrap_or_default();
            format!(
                "WIRING as {seat}   wires {laid}   bandwidth {:.0}{}\n\
                 drag output -> input to wire (replaces what was there) / right-click cut / C close{}",
                s.bandwidth,
                if s.signal_busy > 0.0 {
                    format!("   hands busy {:.1}s", s.signal_busy)
                } else {
                    String::new()
                },
                if hovered.is_empty() {
                    String::new()
                } else {
                    format!("\n{hovered}")
                }
            )
        } else {
            // What the use key would do right now.
            match (wiring.seat, screen.on(wiring.seat)) {
                (_, true) => {
                    if !can.is_empty() {
                        "C: wiring".to_owned()
                    } else {
                        String::new()
                    }
                }
                (Seat::Hacker, false) => "H: van deck".to_owned(),
                // At a lift stop the use key belongs to the lift (#289),
                // so its prompt wins over a console in reach.
                (Seat::Infiltrator, false) => sim_ref
                    .lift_hint()
                    .map(str::to_owned)
                    .or_else(|| {
                        sim_ref
                            .console_in_reach()
                            .map(|c| format!("E: use {}", c.label))
                    })
                    .unwrap_or_default(),
            }
        };
    }
}

/// The hover line for device `i`: what it is, whether it has a panel, and
/// what its one wire in and one wire out are.
pub fn describe(
    net: &idaptik_core::scenario::signal::SignalNetworkDef,
    st: Option<&idaptik_core::scenario::signal::sim::SignalState>,
    i: usize,
) -> String {
    let d = &net.devices[i];
    let links = st.map(|st| st.links.as_slice()).unwrap_or(&[]);
    let whose = |l: &idaptik_core::scenario::signal::LinkDef| {
        if is_building_wire(net, l) {
            "building"
        } else {
            "laid"
        }
    };
    let mut line = format!("{}: {}", d.id, d.kind.summary());
    if d.hidden {
        line.push_str(" Hidden: network only.");
    }
    if let Some(l) = links.iter().find(|l| l.to == d.id) {
        line.push_str(&format!(" In from {} ({}).", l.from, whose(l)));
    }
    if let Some(l) = links.iter().find(|l| l.from == d.id) {
        line.push_str(&format!(" Out to {} ({}).", l.to, whose(l)));
    }
    line
}

/// Gizmo pass on the screen: device markers, ports, wires, the drag line.
pub fn draw_wiring(
    sim: Res<SimState>,
    screen: Res<Screen>,
    wiring: Res<Wiring>,
    cursor: Cursor,
    mut gizmos: Gizmos,
) {
    let sim_ref = &sim.sim;
    let (Some(net), Some(st)) = (
        sim_ref.definition().signal.as_ref(),
        sim_ref.state().signal.as_ref(),
    ) else {
        return;
    };
    if !wiring.shown {
        return;
    }
    // The wiring itself is drawn on each screen's schematic that shows it,
    // in that seat's colour.
    let def = sim_ref.definition();
    let access = sim_ref.signal_access();
    let outs = st.outputs(net, &sim_ref.signal_readout());
    let can = wiring_seats(&sim, &screen);
    for &on in &can {
        let layouts = layout(sim_ref, &ScreenMap::of(def, on));

        for l in &layouts {
            let d = &net.devices[l.index];
            let touchable = seat_can(&access, on, &d.id);
            let seat = seat_tone(on);
            let tone = if touchable {
                seat
            } else {
                seat.with_alpha(0.22)
            };
            gizmos.rect_2d(l.anchor, Vec2::splat(12.0), tone);
            if d.hidden {
                gizmos.rect_2d(l.anchor, Vec2::splat(18.0), tone.with_alpha(0.35));
            }
            gizmos.circle_2d(l.out, PORT_R, tone);
            if outs.get(l.index).copied().unwrap_or(false) {
                gizmos.circle_2d(l.out, PORT_R * 0.5, seat);
            }
            if let Some(pos) = l.input {
                gizmos.rect_2d(pos, Vec2::splat(PORT_R * 1.6), tone);
            }
        }

        for link in &st.links {
            let (Some(fi), Some(ti)) = (net.index_of(&link.from), net.index_of(&link.to)) else {
                continue;
            };
            let Some((a, b)) = wire_ends(&layouts, fi, ti) else {
                continue;
            };
            let high = outs.get(fi).copied().unwrap_or(false);
            let color = match (is_building_wire(net, link), high) {
                (true, false) => BUILDING_WIRE,
                (true, true) => BUILDING_WIRE_HIGH,
                (false, false) => Color::srgba(0.50, 0.88, 0.69, 0.55),
                (false, true) => PHOSPHOR,
            };
            gizmos.line_2d(a, b, color);
            if high {
                gizmos.line_2d(a + Vec2::Y, b + Vec2::Y, color);
            }
        }

        if let Some((i, by)) = wiring.drag
            && by == on
            && let Some(a) = layouts.iter().find(|l| l.index == i).map(|l| l.out)
            && let Some((over, cursor)) = cursor.on_screen(&can)
            && over == on
        {
            gizmos.line_2d(a, cursor, seat_tone(on));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idaptik_core::RunConfig;
    use idaptik_core::scenario::signal::ghost_lobby_wiring::ghost_lobby_wired;

    fn sim() -> GhostLobbySim {
        GhostLobbySim::new(ghost_lobby_wired(), RunConfig::standard(), 7).expect("valid")
    }

    fn map(sim: &GhostLobbySim) -> SceneMap {
        let def = sim.definition();
        SceneMap::of(def)
    }

    #[test]
    fn every_device_is_laid_out_with_its_ports() {
        let sim = sim();
        let layouts = layout(&sim, &map(&sim));
        let net = sim.definition().signal.as_ref().expect("wired");
        assert_eq!(layouts.len(), net.devices.len());
        for l in &layouts {
            let kind = net.devices[l.index].kind;
            assert_eq!(l.input.is_some(), kind.input().is_some(), "{kind:?}");
        }
    }

    #[test]
    fn a_click_on_a_port_finds_that_port() {
        let sim = sim();
        let layouts = layout(&sim, &map(&sim));
        for l in &layouts {
            assert_eq!(out_port_at(&layouts, l.out), Some(l.index));
            if let Some(pos) = l.input {
                assert_eq!(in_port_at(&layouts, pos), Some(l.index));
            }
        }
    }

    #[test]
    fn a_wire_is_hit_by_a_click_on_its_midpoint() {
        let mut def = ghost_lobby_wired();
        if let Some(net) = def.signal.as_mut() {
            net.links = vec![idaptik_core::scenario::signal::LinkDef::new(
                "cam-1", "door-d4",
            )];
        }
        let sim = GhostLobbySim::new(def, RunConfig::standard(), 7).expect("valid");
        let layouts = layout(&sim, &map(&sim));
        let net = sim.definition().signal.as_ref().expect("wired");
        let (a, b) = wire_ends(
            &layouts,
            net.index_of(&"cam-1".into()).expect("from"),
            net.index_of(&"door-d4".into()).expect("to"),
        )
        .expect("laid out");
        assert_eq!(wire_at(&sim, &layouts, (a + b) * 0.5), Some(0));
    }

    #[test]
    fn the_buildings_own_wires_are_told_apart_and_described() {
        let sim = GhostLobbySim::new(
            idaptik_core::scenario::rooftop::ghost_lobby_rooftop(),
            RunConfig::standard(),
            7,
        )
        .expect("valid");
        let net = sim.definition().signal.as_ref().expect("wired");
        let st = sim.state().signal.as_ref();
        let building = idaptik_core::scenario::signal::LinkDef::new("sensor-exit", "door-d4");
        assert!(is_building_wire(net, &building));
        assert!(!is_building_wire(
            net,
            &idaptik_core::scenario::signal::LinkDef::new("cam-0", "door-d1")
        ));
        let i = net.index_of(&"door-d4".into()).expect("d4");
        let line = describe(net, st, i);
        assert!(line.contains("In from sensor-exit (building)"), "{line}");
        let i = net.index_of(&"sensor-hall".into()).expect("sensor");
        assert!(describe(net, st, i).contains("Hidden"));
    }

    #[test]
    fn sensors_sit_on_their_schematic_row() {
        let sim = GhostLobbySim::new(
            idaptik_core::scenario::rooftop::ghost_lobby_rooftop(),
            RunConfig::standard(),
            7,
        )
        .expect("valid");
        let net = sim.definition().signal.as_ref().expect("wired");
        let i = net.index_of(&"sensor-hall".into()).expect("sensor");
        let (_, y) = canvas_anchor(&sim, i).expect("laid out");
        let row = crate::screen::device_row(
            idaptik_core::scenario::console::ScreenKind::Sensor,
            sim.definition().world.floor,
        )
        .0;
        assert_eq!(y, row);
    }
}
