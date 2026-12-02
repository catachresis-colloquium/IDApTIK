//! The signal network: devices wired in series, re-wired in play.
//!
//! The grounded network ([`crate::netsim`]) answers *who can reach what*; this
//! module answers *what happens when they get there*. Every device has at most
//! **one input and one output**, and a wire joins one device's output to
//! another's input. That allows series circuits — camera → door → light, where
//! the camera seeing someone opens the door and lights the room — and nothing
//! wider: no fan-in, no fan-out, no loops, no inverted wires, no logic gates.
//!
//! What each kind emits and accepts is fixed ([`SignalKind`]):
//!
//! | Kind | Output | Input |
//! |---|---|---|
//! | Door | a one-tick impulse as it starts opening or closing | open while the signal is on |
//! | Light | a one-tick impulse as it goes on or off | each off-to-on signal flips it on or off; it stays so |
//! | Vacuum | a one-tick impulse as it starts or ends its route | an on signal, however short, sends it on its route |
//! | Lift | a one-tick impulse as its car sets off and as it arrives | an on signal, however short, sends the car to its next stop |
//! | Camera | on for as long as anyone is in its view | none |
//! | Sensor | on for as long as anyone is in its room | none |
//!
//! A device with an input **passes its input on**: while a wire drives it, its
//! output carries that signal to the next device, so camera → door → door opens
//! both doors for as long as the camera sees someone. Its own impulses add to
//! that when something else changes it (Billy badging through a door).
//!
//! **Both seats wire alike.** Who can touch a device is a property of the
//! device network and the vantage acting on it — where the infiltrator stands
//! or sits, where the hacker has pivoted — never of the seat. So is the
//! price: work done by hand at a device's panel costs time, work done over
//! the network from a deck or console costs bandwidth ([`Via`],
//! [`SignalTuning`]). The host computes access each tick and hands it in as
//! an [`sim::Access`]. There is no wire budget, and a seat may cut any wire
//! whose receiving device it can touch, the building's own included. [`sim::SignalSim`] is the runtime. See
//! ADR-0012.

pub mod ghost_lobby_wiring;
pub mod sim;

use crate::scenario::ids::SignalId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The signal-network payload format this build reads and writes.
pub const SIGNAL_FORMAT: &str = "idaptik-signal/2";

/// What a device is: the physical-function devices the grounded network
/// already knows ([`crate::device::DeviceKind`]). What each emits and accepts
/// is fixed per kind (see the module table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalKind {
    /// A smart door between two rooms.
    Door,
    /// A security camera.
    Camera,
    /// A room's lights.
    Light,
    /// A motion or presence sensor, watching its room.
    Sensor,
    /// The robot vacuum.
    Vacuum,
    /// A lift's controller.
    Lift,
}

/// What a device's output carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    /// A one-tick impulse each time the device changes state, plus whatever
    /// its input is passing on.
    Impulse,
    /// On for as long as the device detects someone.
    Presence,
}

/// How a device's input acts on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMode {
    /// The device follows the signal: open while it is on.
    Hold,
    /// Each off-to-on change flips the device, which then stays as it is:
    /// a light switch. Cutting its wire leaves it as it was.
    Toggle,
    /// An off-to-on change starts the device's job; it must finish before
    /// another off-to-on change can start it again.
    Trigger,
}

impl SignalKind {
    /// What this kind's output carries.
    pub fn output(self) -> OutputMode {
        match self {
            SignalKind::Door | SignalKind::Light | SignalKind::Vacuum | SignalKind::Lift => {
                OutputMode::Impulse
            }
            SignalKind::Camera | SignalKind::Sensor => OutputMode::Presence,
        }
    }

    /// One line a player can read: what the device emits and what it does
    /// with a signal.
    pub fn summary(self) -> &'static str {
        match self {
            SignalKind::Door => {
                "Door: pulses as it opens and as it closes. Held open while its input is on."
            }
            SignalKind::Light => {
                "Light: pulses as it goes on or off. Each signal into it flips it, and it stays."
            }
            SignalKind::Vacuum => {
                "Vacuum: pulses as it sets off and docks. Any signal sends it on its route."
            }
            SignalKind::Lift => {
                "Lift: pulses as the car sets off and arrives. Any signal sends it to its next stop."
            }
            SignalKind::Camera => {
                "Camera: on while it sees anyone, never in the dark. Takes no input."
            }
            SignalKind::Sensor => {
                "Presence sensor: on while anyone is in its room. Takes no input."
            }
        }
    }

    /// How this kind's input acts, or `None` if it has none.
    pub fn input(self) -> Option<InputMode> {
        match self {
            SignalKind::Door => Some(InputMode::Hold),
            SignalKind::Light => Some(InputMode::Toggle),
            SignalKind::Vacuum | SignalKind::Lift => Some(InputMode::Trigger),
            SignalKind::Camera | SignalKind::Sensor => None,
        }
    }
}

/// One device in the network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalDeviceDef {
    pub id: SignalId,
    pub kind: SignalKind,
    pub label: String,
    /// The grounded-network node this device is, if any — how the host
    /// decides whether a remote vantage can reach it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The room it stands in, if any — how the host decides whether the
    /// infiltrator can touch it in person, and the room a sensor watches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    /// Lights only: lit when the run starts.
    #[serde(default, skip_serializing_if = "is_false")]
    pub start_on: bool,
    /// No panel within reach: nobody can work it by hand, only over the
    /// network, from wherever its node can be reached.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A wire from one device's output to another's input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkDef {
    pub from: SignalId,
    pub to: SignalId,
}

impl LinkDef {
    /// Build from raw ids.
    pub fn new(from: &str, to: &str) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

/// What a piece of wiring work costs whoever does it. The host charges it:
/// bandwidth against the link, busy ticks against the hands at the panel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkCost {
    pub bandwidth: u32,
    pub busy_ticks: u32,
}

/// How a device is being worked: the price of wiring follows the means, not
/// the seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    /// By hand, at the device's own panel: costs time.
    Hand,
    /// Over the network, from a deck or a console: costs bandwidth.
    Remote,
}

/// Per-network tuning: the baseline price of laying or cutting one wire, by
/// means. Skills will adjust it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalTuning {
    pub by_hand: WorkCost,
    pub remote: WorkCost,
}

impl SignalTuning {
    /// What one wire costs worked `via` this means.
    pub fn cost(&self, via: Via) -> WorkCost {
        match via {
            Via::Hand => self.by_hand,
            Via::Remote => self.remote,
        }
    }
}

impl Default for SignalTuning {
    /// A second and a half at the panel by hand; ten bandwidth remotely.
    fn default() -> Self {
        Self {
            by_hand: WorkCost {
                bandwidth: 0,
                busy_ticks: 90,
            },
            remote: WorkCost {
                bandwidth: 10,
                busy_ticks: 0,
            },
        }
    }
}

/// A complete signal network: devices, the building's own wiring and tuning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalNetworkDef {
    pub format: String,
    pub network_id: String,
    pub name: String,
    pub devices: Vec<SignalDeviceDef>,
    /// The wiring the building starts with. Players may cut any of it.
    pub links: Vec<LinkDef>,
    #[serde(default)]
    pub tuning: SignalTuning,
}

/// Why a signal network definition, or one wire, is unusable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum SignalValidationError {
    UnsupportedFormat {
        found: String,
    },
    UnsupportedSnapshotFormat {
        found: String,
    },
    DuplicateDevice {
        id: SignalId,
    },
    UnknownDevice {
        id: SignalId,
    },
    /// The receiving device has no input (cameras and sensors).
    NoInput {
        device: SignalId,
    },
    SelfLink {
        device: SignalId,
    },
    /// The receiving device's one input is already wired.
    InputTaken {
        device: SignalId,
    },
    /// The sending device's one output is already wired.
    OutputTaken {
        device: SignalId,
    },
    /// The wire would close a loop back to its own source.
    Loop {
        device: SignalId,
    },
    /// Only a light has an on/off state to start in.
    StartOnNonLight {
        device: SignalId,
    },
}

impl SignalNetworkDef {
    /// The device with this id.
    pub fn device(&self, id: &SignalId) -> Option<&SignalDeviceDef> {
        self.devices.iter().find(|d| &d.id == id)
    }

    /// The index of the device with this id.
    pub fn index_of(&self, id: &SignalId) -> Option<usize> {
        self.devices.iter().position(|d| &d.id == id)
    }

    /// Every problem with the definition; empty means it is playable.
    pub fn validate(&self) -> Vec<SignalValidationError> {
        use SignalValidationError as E;
        let mut errs = Vec::new();
        if self.format != SIGNAL_FORMAT {
            errs.push(E::UnsupportedFormat {
                found: self.format.clone(),
            });
        }
        let mut seen = BTreeSet::new();
        for d in &self.devices {
            if !seen.insert(&d.id) {
                errs.push(E::DuplicateDevice { id: d.id.clone() });
            }
            if d.start_on && d.kind != SignalKind::Light {
                errs.push(E::StartOnNonLight {
                    device: d.id.clone(),
                });
            }
        }
        for (i, l) in self.links.iter().enumerate() {
            errs.extend(self.check_link(&self.links[..i], l));
        }
        errs
    }

    /// Problems with adding wire `l` to the wires already in `links`.
    pub fn check_link(&self, links: &[LinkDef], l: &LinkDef) -> Vec<SignalValidationError> {
        use SignalValidationError as E;
        let mut errs = Vec::new();
        if self.device(&l.from).is_none() {
            errs.push(E::UnknownDevice { id: l.from.clone() });
        }
        match self.device(&l.to) {
            None => errs.push(E::UnknownDevice { id: l.to.clone() }),
            Some(d) if d.kind.input().is_none() => errs.push(E::NoInput {
                device: l.to.clone(),
            }),
            _ => {}
        }
        if l.from == l.to {
            errs.push(E::SelfLink {
                device: l.from.clone(),
            });
        }
        // A wire that cannot exist at all says only that.
        if !errs.is_empty() {
            return errs;
        }
        if links.iter().any(|o| o.to == l.to) {
            errs.push(E::InputTaken {
                device: l.to.clone(),
            });
        }
        if links.iter().any(|o| o.from == l.from) {
            errs.push(E::OutputTaken {
                device: l.from.clone(),
            });
        }
        // With one output per device the circuit downstream of `to` is a
        // single chain: follow it, and a loop is the chain reaching `from`.
        let mut at = &l.to;
        for _ in 0..=links.len() {
            if at == &l.from {
                errs.push(E::Loop {
                    device: l.from.clone(),
                });
                break;
            }
            match links.iter().find(|o| &o.from == at) {
                Some(next) => at = &next.to,
                None => break,
            }
        }
        errs
    }

    /// `Ok` iff [`Self::validate`] found nothing.
    pub fn ok(&self) -> Result<(), Vec<SignalValidationError>> {
        let errs = self.validate();
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

/// Why a signal payload could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalPackError {
    /// The JSON did not parse as a signal network.
    Parse(String),
    /// It parsed but is not playable.
    Invalid(Vec<SignalValidationError>),
}

/// The UMS seam: parse a signal-network payload, gate on its format tag and
/// validate it before the runtime trusts it — the same contract as
/// [`crate::scenario::building::load_building`].
pub fn load_signal_network(json: &str) -> Result<SignalNetworkDef, SignalPackError> {
    let def: SignalNetworkDef =
        serde_json::from_str(json).map_err(|e| SignalPackError::Parse(e.to_string()))?;
    def.ok().map_err(SignalPackError::Invalid)?;
    Ok(def)
}
