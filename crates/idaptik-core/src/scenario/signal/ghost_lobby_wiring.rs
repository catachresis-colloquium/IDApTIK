//! The Ghost Lobby floor's devices as a signal network — a fixture, not
//! authored level design.
//!
//! Every device is derived from a floor definition ([`floor_wiring`]) and
//! carries the grounded-network node id [`crate::scenario::floor_graph`]
//! already gives it: one door per scenario door — every door is a signal
//! device — one camera per scenario camera, one light per room, and the
//! vacuum. The building starts unwired:
//! what is wired to what is level design's to decide.

use super::{SIGNAL_FORMAT, SignalDeviceDef, SignalKind, SignalNetworkDef, SignalTuning};
use crate::scenario::definition::ScenarioDefinition;
use crate::scenario::floor_graph::{
    VACUUM_NODE_ID, camera_node_id, door_node_id, lift_node_id, light_node_id,
};
use crate::scenario::ghost_lobby::ghost_lobby;

/// The committed golden of [`ghost_lobby_wiring`].
pub const GHOST_LOBBY_WIRING_JSON: &str = include_str!("ghost_lobby_wiring.json");

fn device(id: String, kind: SignalKind, label: &str) -> SignalDeviceDef {
    SignalDeviceDef {
        id: id.into(),
        kind,
        label: label.to_owned(),
        node: None,
        room: None,
        start_on: false,
        hidden: false,
    }
}

/// The canonical Ghost Lobby floor's signal network. Signal ids equal node
/// ids.
pub fn ghost_lobby_wiring() -> SignalNetworkDef {
    floor_wiring(&ghost_lobby())
}

/// The signal devices of floor `def`, unwired: whatever doors, cameras and
/// rooms it has. Derive it from the floor as played, after every door is in,
/// so that no door is left out of the network.
pub fn floor_wiring(def: &ScenarioDefinition) -> SignalNetworkDef {
    let mut devices = Vec::new();

    for door in &def.doors {
        let node = door_node_id(door.id.clone());
        // A door stands on the boundary it opens onto: the room starting there.
        let room = def
            .rooms
            .iter()
            .find(|r| (r.x - door.x).abs() < 1e-6)
            .map(|r| r.id.as_str().to_owned());
        devices.push(SignalDeviceDef {
            node: Some(node.clone()),
            room,
            ..device(node, SignalKind::Door, &door.label)
        });
    }
    for (i, cam) in def.cameras.iter().enumerate() {
        let node = camera_node_id(i);
        devices.push(SignalDeviceDef {
            node: Some(node.clone()),
            room: Some(cam.room.as_str().to_owned()),
            ..device(node, SignalKind::Camera, cam.id.as_str())
        });
    }
    for room in &def.rooms {
        let node = light_node_id(room.id.as_str());
        devices.push(SignalDeviceDef {
            node: Some(node.clone()),
            room: Some(room.id.as_str().to_owned()),
            // The building's lights start on; the art's `lit` is the lamp.
            start_on: true,
            ..device(node, SignalKind::Light, &room.name)
        });
    }
    devices.push(SignalDeviceDef {
        node: Some(VACUUM_NODE_ID.to_owned()),
        ..device(
            VACUUM_NODE_ID.to_owned(),
            SignalKind::Vacuum,
            "Robot vacuum",
        )
    });

    for lift in &def.lifts {
        let node = lift_node_id(&lift.id);
        let room = lift.stops.first().and_then(|stop| {
            def.rooms
                .iter()
                .find(|r| r.contains(stop.x))
                .map(|r| r.id.as_str().to_owned())
        });
        devices.push(SignalDeviceDef {
            node: Some(node.clone()),
            room,
            ..device(node, SignalKind::Lift, &lift.label)
        });
    }

    SignalNetworkDef {
        format: SIGNAL_FORMAT.to_owned(),
        network_id: "ghost-lobby-wiring".to_owned(),
        name: format!("{} — signal network", def.name),
        devices,
        links: Vec::new(),
        tuning: SignalTuning::default(),
    }
}

/// The canonical Ghost Lobby with its signal network attached: the floor the
/// frontends play when wiring is on. [`ghost_lobby`] itself stays unwired, so
/// its golden and every recorded replay are untouched.
pub fn ghost_lobby_wired() -> crate::scenario::definition::ScenarioDefinition {
    use crate::scenario::definition::{ConsoleCap, ConsoleDef, ConsolePlace};
    crate::scenario::definition::ScenarioDefinition {
        signal: Some(ghost_lobby_wiring()),
        // The played floor gives a new player time to learn the controls.
        arrival_clock: crate::scenario::definition::ArrivalClock::LeftSpawnRoom,
        consoles: vec![
            // The hacker's own kit: everything they can reach, all of it.
            ConsoleDef {
                id: "van-deck".to_owned(),
                label: "Van deck".to_owned(),
                place: ConsolePlace::Van,
                caps: vec![
                    ConsoleCap::Building,
                    ConsoleCap::Cameras,
                    ConsoleCap::Wiring,
                ],
            },
            // An office PC on the automation segment: building systems and the
            // panel wiring, but no camera feeds — those are on another segment.
            // At the quiet end of the office, clear of the USB's spawn range.
            ConsoleDef {
                id: "office-pc".to_owned(),
                label: "Office PC".to_owned(),
                place: ConsolePlace::Room {
                    room: "office".into(),
                    x: 548.0,
                },
                caps: vec![ConsoleCap::Building, ConsoleCap::Wiring],
            },
        ],
        ..ghost_lobby()
    }
}

/// Ready any floor to play the way the played Ghost Lobby is played: its
/// signal network derived from what it has (`floor_wiring`) if it carries
/// none, the hacker's van deck if it has no consoles, and the arrival clock
/// a new player can learn the controls under. A package carries the floor
/// alone, so this is how the frontend plays one.
pub fn ready_to_play(
    mut def: crate::scenario::definition::ScenarioDefinition,
) -> crate::scenario::definition::ScenarioDefinition {
    use crate::scenario::definition::{ConsoleCap, ConsoleDef, ConsolePlace};
    if def.signal.is_none() {
        def.signal = Some(floor_wiring(&def));
    }
    if def.consoles.is_empty() {
        def.consoles.push(ConsoleDef {
            id: "van-deck".to_owned(),
            label: "Van deck".to_owned(),
            place: ConsolePlace::Van,
            caps: vec![
                ConsoleCap::Building,
                ConsoleCap::Cameras,
                ConsoleCap::Wiring,
            ],
        });
    }
    def.arrival_clock = crate::scenario::definition::ArrivalClock::LeftSpawnRoom;
    def
}
