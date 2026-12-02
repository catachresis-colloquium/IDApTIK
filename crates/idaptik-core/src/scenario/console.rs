//! Consoles: equipment with a screen, and what a screen shows.
//!
//! The hacker has total system knowledge and zero eyes (storyboard §12.1):
//! nobody on the network sees the building, only its systems. A console is a
//! piece of equipment — the deck in the van, a PC on an office desk — and what
//! its screen shows is a pure function of three things:
//!
//! * **reach** — the network session of whoever is using it (the hacker from
//!   wherever they have pivoted to; the infiltrator from the room they stand in);
//! * **capability** — what the equipment can display ([`ConsoleCap`]);
//! * **intel** — what the building's own systems have observed and logged
//!   ([`Intel`]): camera sightings and door passages, each with a time.
//!
//! People are not shown directly. A live camera that can see someone gives
//! an exact fix; otherwise the last fix is shown as an [`Estimate`] whose
//! radius grows with how long ago it was taken, and only if the device that
//! took it is still within reach.
//!
//! The one exception is a tapped **camera feed** ([`FeedView`]): a seat at a
//! screen that can show cameras may open one reachable camera's feed and see
//! the picture itself — everything in its view cone. Video is expensive: an
//! open feed drains bandwidth every second. See
//! `docs/design/sensors-and-vision.md`.
//!
//! [`ConsoleCap`]: crate::scenario::definition::ConsoleCap

use crate::scenario::ids::{DoorId, RoomId};
use crate::scenario::signal::sim::Seat;
use serde::{Deserialize, Serialize};

/// What produced a fix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FixSource {
    /// Camera `index` (definition order) had them in frame.
    Camera { index: usize },
    /// A door controller logged them passing.
    Door { door: DoorId },
}

/// One observation of someone's position, logged by the building.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub x: f64,
    pub t: f64,
    pub room: RoomId,
    pub source: FixSource,
}

/// What the building's systems have observed. Recorded only on a floor that
/// has consoles, so the canonical floor's state is unchanged.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Intel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infiltrator: Option<Fix>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billy: Option<Fix>,
    /// The room the infiltrator was last in, to notice door passages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_room: Option<RoomId>,
}

impl Intel {
    /// Nothing observed yet.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A room as the screen draws it: a labelled box, no picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenRoom {
    pub id: RoomId,
    pub name: String,
    pub x: f64,
    pub w: f64,
}

/// The kind of device a screen lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenKind {
    Door,
    Camera,
    Light,
    Vacuum,
    Sensor,
    Lift,
}

impl ScreenKind {
    /// The signal-network kind this device is.
    pub fn signal_kind(self) -> crate::scenario::signal::SignalKind {
        use crate::scenario::signal::SignalKind as K;
        match self {
            ScreenKind::Door => K::Door,
            ScreenKind::Camera => K::Camera,
            ScreenKind::Light => K::Light,
            ScreenKind::Vacuum => K::Vacuum,
            ScreenKind::Sensor => K::Sensor,
            ScreenKind::Lift => K::Lift,
        }
    }
}

/// One device the screen can see, with its state as the system reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenDevice {
    /// Grounded-network node id.
    pub node: String,
    pub kind: ScreenKind,
    pub label: String,
    /// Canvas x on the floor.
    pub x: f64,
    pub room: Option<RoomId>,
    /// What the system reports, e.g. `ROUTING 1.2s`, `LOOPED 18s`.
    pub status: String,
    /// Position in the grounded graph, for `Command::NetHack`.
    pub net_index: u32,
    /// Whether this seat can act on it from here (the hacker's deck can;
    /// a screen used by the infiltrator is look-only for now).
    pub actionable: bool,
    /// No panel within reach: it can be worked only over the network.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// Where someone probably is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Estimate {
    pub x: f64,
    pub room: RoomId,
    /// Uncertainty, canvas units.
    pub radius: f64,
    /// Seconds since the fix.
    pub age: f64,
    /// A live camera has them in frame right now.
    pub live: bool,
}

/// What an open camera feed costs, in bandwidth per second: more than any
/// difficulty's regeneration, so watching drains the link.
pub const FEED_BANDWIDTH_PER_S: f64 = 9.0;

/// What a tapped feed is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FeedSignal {
    /// The picture.
    Live,
    /// The room is dark: the camera sees nothing.
    Dark,
    /// The camera has no power.
    NoSignal,
}

/// A tapped camera feed as a screen shows it: which camera, and the stretch
/// of floor its cone covers right now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeedView {
    /// Camera index, definition order.
    pub camera: usize,
    pub label: String,
    pub room: RoomId,
    /// The cone's canvas x extent this tick (it sweeps).
    pub lo: f64,
    pub hi: f64,
    pub signal: FeedSignal,
}

/// The feed each seat has open, if any: one at a time per seat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feeds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hacker: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infiltrator: Option<usize>,
}

impl Feeds {
    /// No feed open.
    pub fn is_empty(&self) -> bool {
        self.hacker.is_none() && self.infiltrator.is_none()
    }

    /// The camera `seat` is watching.
    pub fn of(&self, seat: Seat) -> Option<usize> {
        match seat {
            Seat::Hacker => self.hacker,
            Seat::Infiltrator => self.infiltrator,
        }
    }

    /// Set what `seat` is watching.
    pub fn set(&mut self, seat: Seat, camera: Option<usize>) {
        match seat {
            Seat::Hacker => self.hacker = camera,
            Seat::Infiltrator => self.infiltrator = camera,
        }
    }
}

/// Why a feed closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FeedEnd {
    /// Its viewer closed it, or opened another.
    Closed,
    /// The bandwidth ran out.
    NoBandwidth,
    /// The camera, or the screen, is no longer within reach.
    OutOfReach,
}

/// Why a feed would not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FeedDeny {
    /// The seat is not at a screen that can show cameras.
    NoScreen,
    /// No such camera on this floor.
    NoSuchCamera,
    /// The camera is not within this seat's reach.
    OutOfReach,
    /// Not enough bandwidth for even a second of video.
    NoBandwidth,
}

/// Everything one console shows one seat, right now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenView {
    pub console: String,
    pub label: String,
    pub seat: Seat,
    pub rooms: Vec<ScreenRoom>,
    pub devices: Vec<ScreenDevice>,
    pub infiltrator: Option<Estimate>,
    pub billy: Option<Estimate>,
    /// Whether the signal network is drawn and wireable from here.
    pub wiring: bool,
    /// The camera feed this seat has open on this screen, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<FeedView>,
    pub trace: f32,
    pub hops: u32,
    pub bandwidth: f64,
}
