//! The declarative scenario model — content as data.
//!
//! A [`ScenarioDefinition`] is pure serde data: rooms, doors, cameras, hide
//! spots, props, objectives, the difficulty presets, the full tuning table, and
//! the scoring weights. It round-trips through JSON unchanged and validates via
//! [`ScenarioDefinition::validate`], which returns an Exchange-House-style
//! [`ValidationReport`] of named checks; [`ScenarioDefinition::ok`] projects the
//! failed checks into typed [`ValidationError`]s.

use crate::scenario::floor_graph::floor_graph;
use crate::scenario::ids::{CameraId, DoorId, HideSpotId, LoadId, ObjectiveId, RoomId, SignalId};
use crate::scenario::power::{PowerNetworkDef, PowerValidationError};
use crate::scenario::signal::{SignalNetworkDef, SignalValidationError};
use crate::scenario::tuning::{
    ActionKind, ActionSpec, DifficultyId, DifficultyPreset, ScoringDef, TuningConstants,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Small tolerance for float boundary comparisons (contiguity, door edges).
const EPS: f64 = 1e-6;

/// World-level constants: the floor line and overall extent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WorldDef {
    pub floor: f64,
    pub room_offset: f64,
    pub width: f64,
}

/// A room: an `[x, x + w)` span with per-room support / sight quirks baked in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomDef {
    pub id: RoomId,
    pub name: String,
    pub x: f64,
    pub w: f64,
    /// Base support envelope in this room (`0.05..=1.0`).
    pub support: f64,
    /// Extra support while a camera ping is active in this room.
    pub ping_support_bonus: f64,
    /// Billy's sight range multiplier in this room (lit office sees further).
    pub sight_multiplier: f64,
    /// Whether the room is lit (the office USB trap).
    pub lit: bool,
}

impl RoomDef {
    /// Right edge (`x + w`).
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    /// Whether world coordinate `cx` lies in `[x, x + w)`.
    pub fn contains(&self, cx: f64) -> bool {
        cx >= self.x && cx < self.right()
    }
}

/// A door on a room boundary. Opens for everyone; Billy badges through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoorDef {
    pub id: DoorId,
    pub x: f64,
    pub label: String,
}

/// A hide spot: crouch within `radius` of `x` in `room`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HideSpotDef {
    pub id: HideSpotId,
    pub room: RoomId,
    pub x: f64,
    pub radius: f64,
    pub label: String,
}

/// A patrol camera with a sinusoidal sweep over `[range.0, range.1]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraDef {
    pub id: CameraId,
    pub room: RoomId,
    pub x: f64,
    pub range: (f64, f64),
    pub phase: f64,
    /// A stale (laundry) feed never detects.
    pub stale: bool,
}

/// A static prop spawn position (`note.x` / `usb.x` are re-rolled at reset).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PropSpawn {
    pub x: f64,
    pub y: f64,
}

/// The four interactive props.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PropsDef {
    pub note: PropSpawn,
    pub usb: PropSpawn,
    pub chute: PropSpawn,
    pub vacuum: PropSpawn,
}

/// The infiltrator's spawn and body box.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlayerDef {
    pub spawn_x: f64,
    pub spawn_y: f64,
    pub w: f64,
    pub h: f64,
}

/// Billy's spawn and body box.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BillyDef {
    pub spawn_x: f64,
    pub spawn_y: f64,
    pub w: f64,
    pub h: f64,
}

/// Objective category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjectiveKind {
    Note,
    Misdirect,
    Exit,
}

/// A tracked objective for the ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObjectiveDef {
    pub id: ObjectiveId,
    pub kind: ObjectiveKind,
    pub label: String,
    /// Optional room the objective is anchored to (validated to exist).
    pub room: Option<RoomId>,
}

/// A mechanical gate: `door` cannot be held open (by hacker or guard badge)
/// until the infiltrator has held interact at the key information in
/// `key_room`. The garden-path lock of #334: upstairs first, vault after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateDef {
    pub id: String,
    pub door: DoorId,
    pub key_room: RoomId,
    pub key_x: f64,
    pub hold_s: f64,
    pub label: String,
}

/// What a console can show. A screen is a view over the network session of
/// whoever is using it, filtered by what the equipment can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConsoleCap {
    /// Doors, lights and the vacuum: the building automation.
    Building,
    /// Camera feeds, and with them sightings of people.
    Cameras,
    /// The signal network: wires and relays.
    Wiring,
}

/// Where a console physically is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConsolePlace {
    /// In a room on this floor, at canvas `x`. The infiltrator uses it by
    /// standing at it and pressing interact.
    Room { room: RoomId, x: f64 },
    /// In the hacker's van: the hacker's own kit.
    Van,
}

/// A piece of equipment with a screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleDef {
    pub id: String,
    pub label: String,
    pub place: ConsolePlace,
    pub caps: Vec<ConsoleCap>,
}

/// When the arrival countdown (the seeded `arrival` roll) starts running.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrivalClock {
    /// From the first tick (the prototype's behaviour).
    #[default]
    RunStart,
    /// From the moment the infiltrator first leaves the room they spawned in.
    LeftSpawnRoom,
}

impl ArrivalClock {
    fn is_run_start(&self) -> bool {
        *self == ArrivalClock::RunStart
    }
}

/// The (base, span) reset-RNG ranges — draw order is load-bearing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpawnRanges {
    pub note_x: (f64, f64),
    pub usb_x: (f64, f64),
    pub stale_pulse: (f64, f64),
    pub snack_x: (f64, f64),
    pub door_delay: (f64, f64),
    pub operator_door_penalty: f64,
}

/// The complete, self-describing scenario definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioDefinition {
    pub format: String,
    pub scenario_id: String,
    pub name: String,
    pub floor_id: u32,
    pub world: WorldDef,
    pub rooms: Vec<RoomDef>,
    pub doors: Vec<DoorDef>,
    pub hide_spots: Vec<HideSpotDef>,
    pub cameras: Vec<CameraDef>,
    pub props: PropsDef,
    pub player: PlayerDef,
    pub billy: BillyDef,
    pub objectives: Vec<ObjectiveDef>,
    pub actions: BTreeMap<ActionKind, ActionSpec>,
    pub difficulty: BTreeMap<DifficultyId, DifficultyPreset>,
    pub tuning: TuningConstants,
    pub scoring: ScoringDef,
    pub spawn: SpawnRanges,
    /// The floor's signal network (ADR-0012), if it has one. Absent on the
    /// canonical Ghost Lobby, so its golden and every replay are unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<SignalNetworkDef>,
    /// The floor's electrical infrastructure (ADR-0016), if it has one. Absent
    /// everywhere else, so a floor without power — the canonical Ghost Lobby,
    /// every recorded replay, the exchange house — is byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerNetworkDef>,
    /// When Billy's arrival countdown starts. The canonical floor starts it with
    /// the run; a floor for new players can hold it until the infiltrator has
    /// found their way out of the starting room.
    #[serde(default, skip_serializing_if = "ArrivalClock::is_run_start")]
    pub arrival_clock: ArrivalClock,
    /// Equipment with screens on this floor. Empty on the canonical floor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consoles: Vec<ConsoleDef>,
    /// The building's outside: its roof, a rope down the front, hatches, the
    /// street and a front door. Absent on the canonical floor, which starts
    /// inside; a floor with one starts the infiltrator on the roof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exterior: Option<ExteriorDef>,
    /// The building's storeys, when it has more than one. Empty on a
    /// single-storey floor, which is then one implicit storey.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub storeys: Vec<StoreyDef>,
    /// Lifts between storeys. Empty without storeys.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lifts: Vec<LiftDef>,
    /// The floor's declared infrastructure — water zones, pumps and valves,
    /// alarms — and the observations actors get from it. Absent on the
    /// canonical floor, so its golden and every replay are unchanged
    /// (see [`crate::scenario::infra`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infra: Option<crate::scenario::infra::InfraDef>,
    /// A hosted Moletaire companion, when this floor has one. Absent on the
    /// canonical floor; a floor with one drives the companion sim through the
    /// typed boundary and folds its events into the world as observations
    /// (see [`crate::scenario::sim`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mole: Option<MoleHostDef>,
    /// Mechanical upstairs-key gates. Empty on the canonical floor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gates: Vec<GateDef>,
}

/// A Moletaire companion hosted on this floor: where it starts, whether it
/// starts underground, and which coprocessor upgrades are fitted before the
/// run (a stock bay's AudioSynthesiser plays nothing at all).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoleHostDef {
    /// Spawn position, canvas x (body centre, like the props).
    pub spawn_x: f64,
    /// Start tunnelling rather than on the surface.
    #[serde(default)]
    pub underground: bool,
    /// Coprocessor slots upgraded one rung each, applied at construction in
    /// declaration order (a `Vec`, so the upgrade order is content, not map
    /// iteration).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upgrades: Vec<crate::companion::coprocessors::CoprocessorType>,
}

/// Outside the building: the roof the infiltrator starts on, two ways in
/// (a rope down the front facade to the street and the front door, or a hatch
/// straight into a room), and the street in front.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExteriorDef {
    /// Canvas y of the roof's walking surface (feet stand on it).
    pub roof_y: f64,
    /// How far along the roof the body can go (its left edge, like the
    /// floor's clamp).
    pub roof: (f64, f64),
    /// How far down the street the body can go (left edge), outside the front
    /// door.
    pub street_lo: f64,
    /// The rope down the front facade.
    pub rope: RopeDef,
    /// Hatches in the roof, each dropping into the room below.
    pub hatches: Vec<HatchDef>,
    /// The front door: one of `doors`, on the building's outer wall. It is
    /// locked: the infiltrator picks it from the street, or the hacker opens
    /// it like any other door.
    pub front_door: DoorId,
    /// Seconds of picking that open the front door's lock.
    pub pick_time: f64,
    /// The hacker's support outside (the van is in plain sight).
    pub support: f64,
}

/// A rope from the roof's edge down to the street.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RopeDef {
    /// Where on the roof the rope is tied off (body centre).
    pub top_x: f64,
    /// Where it reaches the street, just off the facade (body centre).
    pub foot_x: f64,
    /// Climbing and abseiling speed, canvas units a second.
    pub speed: f64,
}

/// A hatch in the roof over a room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HatchDef {
    pub id: String,
    /// Centre, canvas x.
    pub x: f64,
    pub room: RoomId,
}

/// The first preset field that breaks a run: `trace_threshold` 0 fails on
/// tick 1, `sprint` 0 makes movement noise infinite, and a negative
/// `billy_speed` panics in the guard clamp. Every number must be finite and
/// non-negative.
fn preset_out_of_range(p: &DifficultyPreset) -> Option<&'static str> {
    let numbers = [
        ("arrival", p.arrival.0.min(p.arrival.1)),
        ("player_speed", p.player_speed),
        ("sprint", p.sprint),
        ("billy_speed", p.billy_speed),
        ("billy_sight", p.billy_sight),
        ("support_limit", p.support_limit),
        ("bandwidth_regen", p.bandwidth_regen),
        ("badge_delay", p.badge_delay),
        ("usb_timer", p.usb_timer),
        ("camera_lock", p.camera_lock),
        ("alert_gain", p.alert_gain),
        ("score_mult", p.score_mult),
    ];
    numbers
        .into_iter()
        .find(|(_, v)| !v.is_finite() || *v < 0.0)
        .map(|(f, _)| f)
        .or((p.sprint == 0.0).then_some("sprint"))
        .or((p.trace_threshold == 0).then_some("trace_threshold"))
}

/// One storey of a building.
///
/// The sim's world is a single line, so a storey is a **stretch of it**:
/// `[span.0, span.1)`, disjoint from every other storey's. Its rooms tile the
/// span exactly; doors, cameras, hide spots and props on the storey sit inside
/// it. Every rule that works along x (which room, which door blocks, what a
/// camera sweeps, how far Billy sees) then holds per storey with no change,
/// and nothing on one storey can reach another except through a lift. The
/// frontend stacks the stretches by `level`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreyDef {
    pub id: String,
    pub name: String,
    /// Ground is 0; up is positive.
    pub level: i32,
    pub span: (f64, f64),
}

impl StoreyDef {
    /// Whether world coordinate `x` lies on this storey.
    pub fn contains(&self, x: f64) -> bool {
        x >= self.span.0 && x < self.span.1
    }
}

/// A lift: one shaft, one car, a stop on each storey it serves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftDef {
    pub id: String,
    pub label: String,
    /// In shaft order (bottom first). At least two, each on its own storey.
    pub stops: Vec<LiftStopDef>,
    /// Seconds the car takes per storey travelled.
    pub travel_time: f64,
    /// The stop the car waits at when the run starts.
    pub start: usize,
}

/// Where a lift stops on one storey: the car's doors, canvas x (centre).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftStopDef {
    pub storey: String,
    pub x: f64,
}

/// A typed validation failure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValidationError {
    EmptyRooms,
    DuplicateRoomId(RoomId),
    DuplicateDoorId(DoorId),
    RoomsNotContiguous {
        gap_after: RoomId,
    },
    HideSpotRoomMissing(HideSpotId),
    CameraRoomMissing(CameraId),
    CameraRangeInverted(CameraId),
    DoorOffRoomBoundary(DoorId),
    ArrivalInverted(DifficultyId),
    PlayerSpawnOutOfBounds,
    ObjectiveRoomMissing(ObjectiveId),
    NoExtractionRoom,
    DifficultyMissing(DifficultyId),
    NegativeActionCost(ActionKind),
    SupportOutOfRange(RoomId),
    ObjectSpawnOutOfBounds {
        obj: String,
    },
    /// More cameras than the security subnet can address (see
    /// [`crate::scenario::floor_graph::MAX_CAMERAS`]).
    TooManyCameras {
        count: usize,
        max: usize,
    },
    /// More doors in one room than its automation subnet can address (see
    /// [`crate::scenario::floor_graph::MAX_DOORS_PER_ROOM`]).
    TooManyDoorsInRoom {
        room: RoomId,
        count: usize,
        max: usize,
    },
    /// More doors on the floor than the frontend's door buffer holds (see
    /// [`crate::interp::MAX_DOORS`]).
    TooManyDoors {
        count: usize,
        max: usize,
    },
    /// A difficulty preset value is out of range: not finite, negative, or
    /// zero where zero breaks the run (`sprint`, `trace_threshold`).
    DifficultyValueOutOfRange {
        difficulty: DifficultyId,
        field: String,
    },
    /// A snapshot whose state does not have the shape its definition gives:
    /// `field` is the first sub-state that differs (a short vector the tick
    /// would index past, or a lift car at a stop its floor no longer has).
    SnapshotStateMismatch {
        field: String,
    },
    /// A snapshot whose format tag is not the one this build restores.
    UnsupportedSnapshotFormat {
        found: String,
    },
    /// The floor's signal network does not validate.
    SignalNetwork {
        errors: Vec<SignalValidationError>,
    },
    /// A signal device names a grounded-network node the floor does not carry.
    SignalNodeMissing {
        device: SignalId,
        node: String,
    },
    /// A wired floor has a door that is not a signal device.
    SignalDoorMissing {
        door: DoorId,
    },
    /// A console stands in a room the floor does not have, or outside it.
    ConsoleOffFloor {
        console: String,
    },
    /// A gate names a missing door/room, a key outside its room, or a
    /// non-positive hold.
    GateMalformed {
        gate: String,
    },
    /// A water zone names a room the floor does not have.
    InfraZoneRoomMissing {
        zone: String,
        room: RoomId,
    },
    /// Two water zones share an id.
    InfraDuplicateZone(String),
    /// A water zone's fill time is not a positive, finite number of seconds.
    InfraZoneTimingInvalid {
        zone: String,
    },
    /// A water zone's room has no automation segment, so its derived valve
    /// and pump nodes cannot be addressed (see
    /// [`crate::scenario::floor_graph`]).
    InfraZoneUnaddressable {
        zone: String,
        room: RoomId,
    },
    /// A water zone's manual handle does not stand inside the room it
    /// floods, so nobody could ever reach it to turn it.
    InfraZoneHandleOffRoom {
        zone: String,
        room: RoomId,
    },
    /// Two alarms share an id.
    InfraDuplicateAlarm(String),
    /// An alarm names a room the floor does not have.
    InfraAlarmRoomMissing {
        alarm: String,
        room: RoomId,
    },
    /// A water-triggered alarm names a zone the floor does not declare.
    InfraAlarmZoneMissing {
        alarm: String,
        zone: String,
    },
    /// A tamper alarm watches a grounded-network node the floor does not
    /// carry.
    InfraAlarmWatchMissing {
        alarm: String,
        watch: String,
    },
    /// A hosted mole spawns outside the world.
    MoleSpawnOutOfBounds,
    /// The floor's power network does not validate.
    PowerNetwork {
        errors: Vec<PowerValidationError>,
    },
    /// A power element (a source, feed, breaker, load or hazard) names a room
    /// the floor does not have.
    PowerRoomMissing {
        element: String,
        room: RoomId,
    },
    /// A load says it *is* a signal device the floor's signal network does not
    /// carry. Without that device the load has nothing on the floor to disable.
    PowerSignalMissing {
        load: LoadId,
        signal: SignalId,
    },
    /// An interlock watches a signal device the floor does not carry. The host
    /// only ever reports devices that exist, so a missing one reads as "not
    /// active" for ever: the interlock would silently never hold.
    PowerInterlockSignalMissing {
        interlock: String,
        signal: SignalId,
    },
    /// A storey's span is empty or overlaps another's. Two storeys may share
    /// a level: two buildings side by side each have a first floor.
    StoreysOverlap {
        storey: String,
    },
    /// A room lies on no storey, or straddles two.
    RoomOffStorey {
        room: RoomId,
    },
    /// A storey's rooms do not tile its span exactly.
    StoreyNotTiled {
        storey: String,
    },
    /// A lift with fewer than two stops, two stops on one storey, a stop on
    /// a storey the building does not have or outside its span, a start
    /// stop it does not have, or a travel time that is not positive.
    LiftMalformed {
        lift: String,
    },
}

/// One named check in the Exchange-House-style validation report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub detail: String,
    pub family: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ValidationError>,
}

/// The result of [`ScenarioDefinition::validate`] — a list of named checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub checks: Vec<Check>,
}

impl ValidationReport {
    /// Whether every check passed.
    pub fn passed(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }

    /// The typed errors of all failed checks, or `Ok(())` if all passed.
    pub fn ok(&self) -> Result<(), Vec<ValidationError>> {
        let errs: Vec<ValidationError> = self
            .checks
            .iter()
            .filter(|c| !c.passed)
            .filter_map(|c| c.error.clone())
            .collect();
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

/// Push one check. `err` is `Some` only when the condition failed.
fn check(
    checks: &mut Vec<Check>,
    family: &str,
    id: &str,
    label: &str,
    passed: bool,
    detail: String,
    err: Option<ValidationError>,
) {
    checks.push(Check {
        id: id.to_owned(),
        label: label.to_owned(),
        passed,
        detail,
        family: family.to_owned(),
        error: if passed { None } else { err },
    });
}

impl ScenarioDefinition {
    /// Run the full validation suite, returning a report of named checks.
    ///
    /// Each check reports the *first* violation in its family, so a single
    /// malformed field yields exactly one failed check. When `rooms` is empty
    /// the room-dependent checks are skipped (they would all fail vacuously).
    pub fn validate(&self) -> ValidationReport {
        let mut checks: Vec<Check> = Vec::new();

        // --- rooms present -------------------------------------------------
        let rooms_present = !self.rooms.is_empty();
        check(
            &mut checks,
            "rooms",
            "rooms.present",
            "At least one room is defined",
            rooms_present,
            format!("{} room(s)", self.rooms.len()),
            Some(ValidationError::EmptyRooms),
        );

        if rooms_present {
            self.validate_rooms(&mut checks);
            self.validate_storeys(&mut checks);
            self.validate_gates(&mut checks);
        }

        // --- doors: unique ids (boundary check needs rooms; done above) ----
        {
            let mut dup: Option<DoorId> = None;
            let mut seen: Vec<&DoorId> = Vec::new();
            for d in &self.doors {
                if seen.iter().any(|s| **s == d.id) {
                    dup = Some(d.id.clone());
                    break;
                }
                seen.push(&d.id);
            }
            check(
                &mut checks,
                "doors",
                "doors.unique_ids",
                "Door ids are unique",
                dup.is_none(),
                dup.as_ref()
                    .map(|d| format!("duplicate {d}"))
                    .unwrap_or_else(|| "all unique".into()),
                dup.map(ValidationError::DuplicateDoorId),
            );
        }

        // --- difficulties present + arrival ordered ------------------------
        for id in DifficultyId::ALL {
            let present = self.difficulty.contains_key(&id);
            check(
                &mut checks,
                "difficulty",
                "difficulty.present",
                "All three difficulties are present",
                present,
                format!("{id:?} present={present}"),
                Some(ValidationError::DifficultyMissing(id)),
            );
            if let Some(p) = self.difficulty.get(&id) {
                let ordered = p.arrival.0 <= p.arrival.1;
                check(
                    &mut checks,
                    "difficulty",
                    "difficulty.arrival_ordered",
                    "Arrival window is non-inverted",
                    ordered,
                    format!("{id:?} arrival={:?}", p.arrival),
                    Some(ValidationError::ArrivalInverted(id)),
                );
                let bad = preset_out_of_range(p);
                check(
                    &mut checks,
                    "difficulty",
                    "difficulty.values_in_range",
                    "Preset values are finite and in range",
                    bad.is_none(),
                    format!("{id:?} out of range: {}", bad.unwrap_or("none")),
                    bad.map(|field| ValidationError::DifficultyValueOutOfRange {
                        difficulty: id,
                        field: field.into(),
                    }),
                );
            }
        }

        // --- actions: non-negative cost/cooldown ---------------------------
        {
            let bad = self
                .actions
                .iter()
                .find(|(_, s)| s.cost < 0.0 || s.cooldown < 0.0)
                .map(|(k, _)| *k);
            check(
                &mut checks,
                "actions",
                "actions.non_negative",
                "Action cost and cooldown are non-negative",
                bad.is_none(),
                bad.map(|k| format!("{k:?} is negative"))
                    .unwrap_or_else(|| "all non-negative".into()),
                bad.map(ValidationError::NegativeActionCost),
            );
        }

        // --- addressing capacity ---------------------------------------------
        // The floor graph addresses every camera and door by a host octet; the
        // caps are derived from the same constants the derivation uses, so the
        // two cannot drift. Overflow here would once have panicked
        // `GhostLobbySim::new` deep inside `floor_graph`; now it is a plain
        // validation failure.
        {
            let max = crate::scenario::floor_graph::MAX_CAMERAS;
            let count = self.cameras.len();
            check(
                &mut checks,
                "capacity",
                "capacity.cameras",
                "Cameras fit the security subnet's host range",
                count <= max,
                format!("{count} camera(s), max {max}"),
                Some(ValidationError::TooManyCameras { count, max }),
            );
        }
        {
            let max = crate::interp::MAX_DOORS;
            let count = self.doors.len();
            check(
                &mut checks,
                "capacity",
                "capacity.doors",
                "Doors fit the frontend's door buffer",
                count <= max,
                format!("{count} door(s), max {max}"),
                Some(ValidationError::TooManyDoors { count, max }),
            );
        }
        if rooms_present {
            let max = crate::scenario::floor_graph::MAX_DOORS_PER_ROOM;
            let mut per_room: Vec<usize> = vec![0; self.rooms.len()];
            for d in &self.doors {
                let index = crate::scenario::sim::GhostLobbySim::room_index_at(self, d.x);
                if let Some(slot) = per_room.get_mut(index) {
                    *slot += 1;
                }
            }
            let over = per_room
                .iter()
                .enumerate()
                .find(|(_, n)| **n > max)
                .and_then(|(i, n)| self.rooms.get(i).map(|r| (r.id.clone(), *n)));
            check(
                &mut checks,
                "capacity",
                "capacity.doors_per_room",
                "Each room's doors fit its automation subnet's host range",
                over.is_none(),
                over.as_ref()
                    .map(|(room, n)| format!("{room} has {n} door(s), max {max}"))
                    .unwrap_or_else(|| format!("all rooms within {max}")),
                over.map(|(room, count)| ValidationError::TooManyDoorsInRoom { room, count, max }),
            );
        }

        // --- extraction path exists ----------------------------------------
        {
            let has_exit = self
                .objectives
                .iter()
                .any(|o| o.kind == ObjectiveKind::Exit);
            check(
                &mut checks,
                "objectives",
                "objectives.extraction",
                "At least one extraction objective exists",
                has_exit,
                format!("exit objective present={has_exit}"),
                Some(ValidationError::NoExtractionRoom),
            );
        }

        // --- signal network (only when the floor has one, so a floor without
        // wiring reports exactly the checks it always did) -------------------
        if let Some(net) = &self.signal {
            let errors = net.validate();
            check(
                &mut checks,
                "signal",
                "signal.valid",
                "The signal network validates",
                errors.is_empty(),
                format!(
                    "{} device(s), {} problem(s)",
                    net.devices.len(),
                    errors.len()
                ),
                Some(ValidationError::SignalNetwork { errors }),
            );
            let graph = floor_graph(self);
            let missing = net.devices.iter().find_map(|d| {
                let node = d.node.as_ref()?;
                graph
                    .node(node)
                    .is_none()
                    .then(|| (d.id.clone(), node.clone()))
            });
            check(
                &mut checks,
                "signal",
                "signal.nodes",
                "Every signal device's node exists on the floor",
                missing.is_none(),
                format!("missing={missing:?}"),
                missing.map(|(device, node)| ValidationError::SignalNodeMissing { device, node }),
            );
            // Every door is a signal device: no door is left outside the
            // wiring, however it was added to the floor.
            let unwired = self.doors.iter().find(|door| {
                let node = crate::scenario::floor_graph::door_node_id(door.id.clone());
                !net.devices.iter().any(|d| {
                    d.kind == crate::scenario::signal::SignalKind::Door
                        && d.node.as_deref() == Some(node.as_str())
                })
            });
            check(
                &mut checks,
                "signal",
                "signal.doors",
                "Every door is a signal device",
                unwired.is_none(),
                format!("unwired={:?}", unwired.map(|d| &d.id)),
                unwired.map(|d| ValidationError::SignalDoorMissing { door: d.id.clone() }),
            );
        }

        // --- power network (only when the floor has one) ---------------------
        if let Some(net) = &self.power {
            let errors = net.validate();
            check(
                &mut checks,
                "power",
                "power.valid",
                "The power network validates",
                errors.is_empty(),
                format!("{} load(s), {} problem(s)", net.loads.len(), errors.len()),
                Some(ValidationError::PowerNetwork { errors }),
            );

            // Every element that names a room stands in one this floor has.
            let mut placements: Vec<(String, RoomId)> = Vec::new();
            for s in &net.sources {
                if let Some(room) = &s.room {
                    placements.push((s.id.0.clone(), room.clone()));
                }
            }
            for f in &net.feeds {
                if let Some(room) = &f.room {
                    placements.push((f.id.0.clone(), room.clone()));
                }
            }
            for b in &net.breakers {
                if let Some(room) = &b.room {
                    placements.push((b.id.0.clone(), room.clone()));
                }
            }
            for l in &net.loads {
                if let Some(room) = &l.room {
                    placements.push((l.id.0.clone(), room.clone()));
                }
            }
            for h in &net.hazards {
                placements.push((h.id.0.clone(), h.room.clone()));
            }
            let missing_room = placements
                .into_iter()
                .find(|(_, room)| !self.rooms.iter().any(|r| &r.id == room));
            check(
                &mut checks,
                "power",
                "power.rooms",
                "Every power element stands in a room on this floor",
                missing_room.is_none(),
                format!("missing={missing_room:?}"),
                missing_room
                    .map(|(element, room)| ValidationError::PowerRoomMissing { element, room }),
            );

            // Every load that is a device names a device this floor carries.
            let missing_signal = net.loads.iter().find_map(|l| {
                let signal = l.signal.as_ref()?;
                let present = self
                    .signal
                    .as_ref()
                    .is_some_and(|net| net.device(signal).is_some());
                (!present).then(|| (l.id.clone(), signal.clone()))
            });
            check(
                &mut checks,
                "power",
                "power.signals",
                "Every powered device exists in the signal network",
                missing_signal.is_none(),
                format!("missing={missing_signal:?}"),
                missing_signal
                    .map(|(load, signal)| ValidationError::PowerSignalMissing { load, signal }),
            );

            // Every interlock that watches a signal watches one that exists.
            // An interlock is a safety rule; one wired to nothing is worse than
            // none at all, because it reads as protection and holds nothing.
            let missing_interlock = net.interlocks.iter().find_map(|il| {
                let signal = match &il.holds_when {
                    crate::scenario::power::InterlockWhen::SignalActive(sig)
                    | crate::scenario::power::InterlockWhen::SignalLocked(sig) => sig,
                    crate::scenario::power::InterlockWhen::LoadOperating(_) => return None,
                };
                let present = self
                    .signal
                    .as_ref()
                    .is_some_and(|net| net.device(signal).is_some());
                (!present).then(|| (il.id.clone(), signal.clone()))
            });
            check(
                &mut checks,
                "power",
                "power.interlocks",
                "Every interlock watches a signal device this floor carries",
                missing_interlock.is_none(),
                format!("missing={missing_interlock:?}"),
                missing_interlock.map(|(interlock, signal)| {
                    ValidationError::PowerInterlockSignalMissing { interlock, signal }
                }),
            );
        }

        // --- consoles stand inside the room they name (only when present) ---
        if !self.consoles.is_empty() {
            let off = self.consoles.iter().find(|c| match &c.place {
                ConsolePlace::Van => false,
                ConsolePlace::Room { room, x } => !self
                    .rooms
                    .iter()
                    .any(|r| &r.id == room && *x >= r.x && *x < r.x + r.w),
            });
            check(
                &mut checks,
                "consoles",
                "consoles.placed",
                "Every console stands inside the room it names",
                off.is_none(),
                format!("off-floor={:?}", off.map(|c| &c.id)),
                off.map(|c| ValidationError::ConsoleOffFloor {
                    console: c.id.clone(),
                }),
            );
        }

        // --- infrastructure (only when the floor declares any, so a floor
        // without it reports exactly the checks it always did) ---------------
        if let Some(infra) = &self.infra {
            self.validate_infra(infra, &mut checks);
        }

        // --- hosted companion (only when the floor has one) -----------------
        if let Some(mole) = &self.mole {
            let inside = mole.spawn_x >= 0.0 && mole.spawn_x <= self.world.width;
            check(
                &mut checks,
                "mole",
                "mole.spawn_in_bounds",
                "A hosted mole spawns inside the world",
                inside,
                format!("spawn_x={}", mole.spawn_x),
                Some(ValidationError::MoleSpawnOutOfBounds),
            );
        }

        ValidationReport { checks }
    }

    // Infrastructure-dependent checks (only run when `infra` is present).
    // Each check reports the first violation in its family, matching the rest
    // of the suite. Dangling references, duplicates, timing and addressability
    // are the level-authoring surface's business: a zone nobody can reach or
    // an alarm watching a node that does not exist is invalid content, not an
    // intended challenge.
    /// Append checks for zone and alarm ids, room and trigger references,
    /// fill times, network addressability, and manual handle placement.
    /// Each check records only its first violation.
    fn validate_infra(&self, infra: &crate::scenario::infra::InfraDef, checks: &mut Vec<Check>) {
        // Zones: unique ids.
        let dup_zone = infra
            .water_zones
            .iter()
            .enumerate()
            .find(|(i, z)| infra.water_zones.iter().take(*i).any(|e| e.id == z.id))
            .map(|(_, z)| z.id.clone());
        check(
            checks,
            "infra",
            "infra.zones.unique_ids",
            "Water zone ids are unique",
            dup_zone.is_none(),
            dup_zone
                .as_ref()
                .map(|z| format!("duplicate {z}"))
                .unwrap_or_else(|| "all unique".into()),
            dup_zone.map(ValidationError::InfraDuplicateZone),
        );

        // Zones: rooms exist.
        let room_missing = infra
            .water_zones
            .iter()
            .find(|z| !self.rooms.iter().any(|r| r.id == z.room));
        check(
            checks,
            "infra",
            "infra.zones.rooms_known",
            "Every water zone floods a room the floor has",
            room_missing.is_none(),
            room_missing
                .as_ref()
                .map(|z| format!("{} -> {}", z.id, z.room))
                .unwrap_or_else(|| "all known".into()),
            room_missing.map(|z| ValidationError::InfraZoneRoomMissing {
                zone: z.id.clone(),
                room: z.room.clone(),
            }),
        );

        // Zones: positive finite fill times.
        let bad_time = infra
            .water_zones
            .iter()
            .find(|z| !(z.fill_time.is_finite() && z.fill_time > 0.0));
        check(
            checks,
            "infra",
            "infra.zones.timing",
            "Every water zone fills in a positive, finite time",
            bad_time.is_none(),
            bad_time
                .as_ref()
                .map(|z| format!("{} fill_time={}", z.id, z.fill_time))
                .unwrap_or_else(|| "all timed".into()),
            bad_time.map(|z| ValidationError::InfraZoneTimingInvalid { zone: z.id.clone() }),
        );

        // Zones: addressable — the room's automation segment exists, so the
        // derived valve/pump nodes the floor graph mints are reachable at all.
        let graph = floor_graph(self);
        let unaddressable = infra.water_zones.iter().find(|z| {
            graph
                .node(crate::scenario::floor_graph::valve_node_id(&z.id).as_str())
                .is_none()
        });
        check(
            checks,
            "infra",
            "infra.zones.addressable",
            "Every water zone's derived valve/pump nodes are addressable",
            unaddressable.is_none(),
            unaddressable
                .as_ref()
                .map(|z| format!("{} in {}", z.id, z.room))
                .unwrap_or_else(|| "all addressable".into()),
            unaddressable.map(|z| ValidationError::InfraZoneUnaddressable {
                zone: z.id.clone(),
                room: z.room.clone(),
            }),
        );

        // Zones: the manual handle stands inside the room it floods. A handle
        // in the wrong room (or none) is one nobody could ever reach, so the
        // zone's physical release — one of the ways a floor is meant to be
        // solvable — would be unreachable content, not a challenge.
        let off_handle = infra.water_zones.iter().find(|z| {
            !self
                .rooms
                .iter()
                .any(|r| r.id == z.room && z.valve_x >= r.x && z.valve_x < r.x + r.w)
        });
        check(
            checks,
            "infra",
            "infra.zones.handle_in_room",
            "Every water zone's manual handle stands in the room it floods",
            off_handle.is_none(),
            off_handle
                .as_ref()
                .map(|z| format!("{} valve_x={} in {}", z.id, z.valve_x, z.room))
                .unwrap_or_else(|| "all placed".into()),
            off_handle.map(|z| ValidationError::InfraZoneHandleOffRoom {
                zone: z.id.clone(),
                room: z.room.clone(),
            }),
        );

        // Alarms: unique ids.
        let dup_alarm = infra
            .alarms
            .iter()
            .enumerate()
            .find(|(i, a)| infra.alarms.iter().take(*i).any(|e| e.id == a.id))
            .map(|(_, a)| a.id.clone());
        check(
            checks,
            "infra",
            "infra.alarms.unique_ids",
            "Alarm ids are unique",
            dup_alarm.is_none(),
            dup_alarm
                .as_ref()
                .map(|a| format!("duplicate {a}"))
                .unwrap_or_else(|| "all unique".into()),
            dup_alarm.map(ValidationError::InfraDuplicateAlarm),
        );

        // Alarms: rooms exist.
        let alarm_room = infra
            .alarms
            .iter()
            .find(|a| !self.rooms.iter().any(|r| r.id == a.room));
        check(
            checks,
            "infra",
            "infra.alarms.rooms_known",
            "Every alarm stands in a room the floor has",
            alarm_room.is_none(),
            alarm_room
                .as_ref()
                .map(|a| format!("{} -> {}", a.id, a.room))
                .unwrap_or_else(|| "all known".into()),
            alarm_room.map(|a| ValidationError::InfraAlarmRoomMissing {
                alarm: a.id.clone(),
                room: a.room.clone(),
            }),
        );

        // Alarms: references resolve — a water trip names a declared zone, a
        // tamper trip watches a node the floor graph carries.
        let bad_ref = infra.alarms.iter().find_map(|a| match &a.trip {
            crate::scenario::infra::AlarmTrip::Water { zone } => {
                (!infra.water_zones.iter().any(|z| &z.id == zone)).then(|| {
                    ValidationError::InfraAlarmZoneMissing {
                        alarm: a.id.clone(),
                        zone: zone.clone(),
                    }
                })
            }
            crate::scenario::infra::AlarmTrip::PowerLost { watch } => (graph
                .node(watch.as_str())
                .is_none())
            .then(|| ValidationError::InfraAlarmWatchMissing {
                alarm: a.id.clone(),
                watch: watch.clone(),
            }),
        });
        check(
            checks,
            "infra",
            "infra.alarms.references",
            "Every alarm's trigger references a zone or node the floor carries",
            bad_ref.is_none(),
            bad_ref
                .as_ref()
                .map(|e| format!("{e:?}"))
                .unwrap_or_else(|| "all resolved".into()),
            bad_ref,
        );
    }

    /// Convenience: `validate().ok()`.
    pub fn ok(&self) -> Result<(), Vec<ValidationError>> {
        self.validate().ok()
    }

    /// The index of the storey world coordinate `x` lies on: `None` on a
    /// single-storey floor, or off every storey.
    pub fn storey_at(&self, x: f64) -> Option<usize> {
        self.storeys.iter().position(|st| st.contains(x))
    }

    /// The stretch of world line the storey under `x` covers; on a
    /// single-storey floor, the whole world.
    pub fn storey_span_at(&self, x: f64) -> (f64, f64) {
        self.storey_at(x)
            .map(|i| self.storeys[i].span)
            .unwrap_or_else(|| self.world_bounds())
    }

    /// The storey with id `id`.
    pub fn storey(&self, id: &str) -> Option<usize> {
        self.storeys.iter().position(|st| st.id == id)
    }

    /// Storey and lift checks: only on a floor with storeys, so a
    /// single-storey floor's report is unchanged.
    fn validate_storeys(&self, checks: &mut Vec<Check>) {
        if self.storeys.is_empty() && self.lifts.is_empty() {
            return;
        }
        // Storeys: non-empty spans, no overlaps. Levels may repeat across
        // buildings (the embassy's first floor and the warehouse platforms
        // are both level 1); a lift's travel time reads only its own stops.
        let overlap = self.storeys.iter().enumerate().find_map(|(i, a)| {
            // Not `>`: a NaN span is bad too.
            let bad = a.span.1.partial_cmp(&a.span.0) != Some(std::cmp::Ordering::Greater)
                || self
                    .storeys
                    .iter()
                    .enumerate()
                    .any(|(j, b)| i != j && a.span.0 < b.span.1 && b.span.0 < a.span.1);
            bad.then(|| a.id.clone())
        });
        let overlap = overlap.or_else(|| {
            self.storeys
                .is_empty()
                .then(|| "(none: lifts need storeys)".to_owned())
        });
        check(
            checks,
            "storeys",
            "storeys.disjoint",
            "Storeys have their own stretches of the world (levels may repeat across buildings)",
            overlap.is_none(),
            format!("overlap={overlap:?}"),
            overlap.map(|storey| ValidationError::StoreysOverlap { storey }),
        );

        // Every room on exactly one storey.
        let off = self
            .rooms
            .iter()
            .find(|r| {
                let Some(i) = self.storey_at(r.x) else {
                    return true;
                };
                r.right() > self.storeys[i].span.1 + EPS
            })
            .map(|r| r.id.clone());
        check(
            checks,
            "storeys",
            "storeys.rooms_on_storey",
            "Every room stands on one storey",
            off.is_none(),
            format!("off={off:?}"),
            off.map(|room| ValidationError::RoomOffStorey { room }),
        );

        // Each storey's rooms tile its span.
        let untiled = self
            .storeys
            .iter()
            .enumerate()
            .find(|(i, st)| {
                let mut rooms = self
                    .rooms
                    .iter()
                    .filter(|r| self.storey_at(r.x) == Some(*i));
                let first = rooms.next();
                let last = rooms.next_back().or(first);
                match (first, last) {
                    (Some(f), Some(l)) => {
                        (f.x - st.span.0).abs() > EPS || (l.right() - st.span.1).abs() > EPS
                    }
                    _ => true,
                }
            })
            .map(|(_, st)| st.id.clone());
        check(
            checks,
            "storeys",
            "storeys.tiled",
            "Each storey's rooms tile it from end to end",
            untiled.is_none(),
            format!("untiled={untiled:?}"),
            untiled.map(|storey| ValidationError::StoreyNotTiled { storey }),
        );

        // Lifts: two or more stops, each on its own real storey, inside it.
        let bad_lift = self
            .lifts
            .iter()
            .find(|l| {
                let storeys: Vec<Option<usize>> =
                    l.stops.iter().map(|s| self.storey(&s.storey)).collect();
                let distinct = storeys
                    .iter()
                    .enumerate()
                    .all(|(i, a)| storeys.iter().skip(i + 1).all(|b| a != b));
                l.stops.len() < 2
                    || !distinct
                    || l.start >= l.stops.len()
                    || l.travel_time.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
                    || l.stops
                        .iter()
                        .zip(&storeys)
                        .any(|(stop, st)| st.is_none_or(|i| !self.storeys[i].contains(stop.x)))
            })
            .map(|l| l.id.clone());
        check(
            checks,
            "lifts",
            "lifts.well_formed",
            "Every lift stops on two or more storeys, once on each",
            bad_lift.is_none(),
            format!("bad={bad_lift:?}"),
            bad_lift.map(|lift| ValidationError::LiftMalformed { lift }),
        );
    }

    fn validate_gates(&self, checks: &mut Vec<Check>) {
        if self.gates.is_empty() {
            return;
        }
        let bad = self
            .gates
            .iter()
            .find(|g| {
                !self.doors.iter().any(|d| d.id == g.door)
                    || !self
                        .rooms
                        .iter()
                        .any(|r| r.id == g.key_room && g.key_x >= r.x && g.key_x < r.right())
                    || g.hold_s.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            })
            .map(|g| g.id.clone());
        check(
            checks,
            "gates",
            "gates.well_formed",
            "Every gate locks a real door from key information in a real room",
            bad.is_none(),
            format!("bad={bad:?}"),
            bad.map(|gate| ValidationError::GateMalformed { gate }),
        );
    }

    // Room-dependent checks (only run when `rooms` is non-empty).
    fn validate_rooms(&self, checks: &mut Vec<Check>) {
        // unique room ids
        let mut dup_room: Option<RoomId> = None;
        {
            let mut seen: Vec<&RoomId> = Vec::new();
            for r in &self.rooms {
                if seen.iter().any(|s| **s == r.id) {
                    dup_room = Some(r.id.clone());
                    break;
                }
                seen.push(&r.id);
            }
        }
        check(
            checks,
            "rooms",
            "rooms.unique_ids",
            "Room ids are unique",
            dup_room.is_none(),
            dup_room
                .as_ref()
                .map(|r| format!("duplicate {r}"))
                .unwrap_or_else(|| "all unique".into()),
            dup_room.map(ValidationError::DuplicateRoomId),
        );

        // contiguity: room[i].right() == room[i+1].x
        let mut gap: Option<RoomId> = None;
        for pair in self.rooms.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            // Storeys are separate stretches: the step between them is not a gap.
            if self.storey_at(a.x) != self.storey_at(b.x) {
                continue;
            }
            if (a.right() - b.x).abs() > EPS {
                gap = Some(a.id.clone());
                break;
            }
        }
        check(
            checks,
            "rooms",
            "rooms.contiguous",
            "Rooms tile the world with no gaps or overlaps",
            gap.is_none(),
            gap.as_ref()
                .map(|r| format!("gap after {r}"))
                .unwrap_or_else(|| "contiguous".into()),
            gap.map(|gap_after| ValidationError::RoomsNotContiguous { gap_after }),
        );

        // room support in [0.05, 1.0]
        let bad_support = self
            .rooms
            .iter()
            .find(|r| !(0.05..=1.0).contains(&r.support))
            .map(|r| r.id.clone());
        check(
            checks,
            "rooms",
            "rooms.support_range",
            "Room support is within [0.05, 1.0]",
            bad_support.is_none(),
            bad_support
                .as_ref()
                .map(|r| format!("{r} support out of range"))
                .unwrap_or_else(|| "in range".into()),
            bad_support.map(ValidationError::SupportOutOfRange),
        );

        // door x on a room boundary
        let boundary_bad = self
            .doors
            .iter()
            .find(|d| !self.is_on_boundary(d.x))
            .map(|d| d.id.clone());
        check(
            checks,
            "doors",
            "doors.on_boundary",
            "Every door sits on a room boundary",
            boundary_bad.is_none(),
            boundary_bad
                .as_ref()
                .map(|d| format!("{d} off boundary"))
                .unwrap_or_else(|| "all on boundaries".into()),
            boundary_bad.map(ValidationError::DoorOffRoomBoundary),
        );

        // hide spot rooms exist
        let hide_bad = self
            .hide_spots
            .iter()
            .find(|h| !self.has_room(&h.room))
            .map(|h| h.id.clone());
        check(
            checks,
            "hide_spots",
            "hide_spots.room_exists",
            "Every hide spot references a real room",
            hide_bad.is_none(),
            hide_bad
                .as_ref()
                .map(|h| format!("{h} references a missing room"))
                .unwrap_or_else(|| "all valid".into()),
            hide_bad.map(ValidationError::HideSpotRoomMissing),
        );

        // camera rooms exist
        let cam_room_bad = self
            .cameras
            .iter()
            .find(|c| !self.has_room(&c.room))
            .map(|c| c.id.clone());
        check(
            checks,
            "cameras",
            "cameras.room_exists",
            "Every camera references a real room",
            cam_room_bad.is_none(),
            cam_room_bad
                .as_ref()
                .map(|c| format!("{c} references a missing room"))
                .unwrap_or_else(|| "all valid".into()),
            cam_room_bad.map(ValidationError::CameraRoomMissing),
        );

        // camera ranges non-inverted
        let cam_range_bad = self
            .cameras
            .iter()
            .find(|c| c.range.0 >= c.range.1)
            .map(|c| c.id.clone());
        check(
            checks,
            "cameras",
            "cameras.range_ordered",
            "Every camera sweep range is non-inverted",
            cam_range_bad.is_none(),
            cam_range_bad
                .as_ref()
                .map(|c| format!("{c} range inverted"))
                .unwrap_or_else(|| "all ordered".into()),
            cam_range_bad.map(ValidationError::CameraRangeInverted),
        );

        // objective rooms exist
        let obj_bad = self
            .objectives
            .iter()
            .find(|o| o.room.as_ref().is_some_and(|r| !self.has_room(r)))
            .map(|o| o.id.clone());
        check(
            checks,
            "objectives",
            "objectives.room_exists",
            "Every objective room reference resolves",
            obj_bad.is_none(),
            obj_bad
                .as_ref()
                .map(|o| format!("{o} references a missing room"))
                .unwrap_or_else(|| "all valid".into()),
            obj_bad.map(ValidationError::ObjectiveRoomMissing),
        );

        // player spawn within world bounds
        let (left, right) = self.world_bounds();
        let player_ok = self.player.spawn_x >= left && self.player.spawn_x <= right;
        check(
            checks,
            "player",
            "player.spawn_in_bounds",
            "Player spawns within the world",
            player_ok,
            format!("spawn_x={} bounds=[{left}, {right}]", self.player.spawn_x),
            Some(ValidationError::PlayerSpawnOutOfBounds),
        );

        // note / usb static spawns within world bounds
        for (name, x) in [("note", self.props.note.x), ("usb", self.props.usb.x)] {
            let in_bounds = x >= left && x <= right;
            check(
                checks,
                "props",
                "props.spawn_in_bounds",
                "Prop spawn base is within the world",
                in_bounds,
                format!("{name}.x={x} bounds=[{left}, {right}]"),
                Some(ValidationError::ObjectSpawnOutOfBounds {
                    obj: name.to_owned(),
                }),
            );
        }
    }

    fn has_room(&self, id: &RoomId) -> bool {
        self.rooms.iter().any(|r| &r.id == id)
    }

    fn is_on_boundary(&self, x: f64) -> bool {
        self.rooms
            .iter()
            .any(|r| (r.x - x).abs() <= EPS || (r.right() - x).abs() <= EPS)
    }

    /// Leftmost room `x` and rightmost room `right()`.
    fn world_bounds(&self) -> (f64, f64) {
        let left = self.rooms.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
        let right = self
            .rooms
            .iter()
            .map(|r| r.right())
            .fold(f64::NEG_INFINITY, f64::max);
        (left, right)
    }
}
