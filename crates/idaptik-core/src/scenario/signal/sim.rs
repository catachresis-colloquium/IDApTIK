//! The deterministic signal-network runtime.
//!
//! [`SignalSim::apply`] takes one [`SignalCommand`] (lay or cut a wire) and
//! returns the events it produced; [`SignalSim::step`] advances one fixed tick
//! against the host's [`Readout`] of the world and returns the events that
//! tick produced.
//!
//! # Tick semantics
//!
//! Every output is read at the *start* of the tick — from the world the host
//! reads out, and from each device's input as it stood last tick — and every
//! input then takes its new signal, so a signal crosses exactly one wire per
//! tick. An impulse output is on for the one tick in which the host first
//! reports the device's new state.

use super::{
    InputMode, LinkDef, OutputMode, SignalKind, SignalNetworkDef, SignalValidationError, Via,
    WorkCost,
};
use crate::scenario::ids::SignalId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The snapshot format this build reads and writes.
pub const SIGNAL_SNAPSHOT_FORMAT: &str = "idaptik-signal-snapshot/2";

/// Who is doing the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seat {
    Infiltrator,
    Hacker,
}

/// Which devices each seat can touch right now, and by what means. The host
/// computes this from where each seat is acting from — the infiltrator's room
/// and any console they sit at, the hacker's pivot — and hands it in with
/// every command. Two seats acting from the same vantage touch the same
/// devices by the same means, at the same price.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub infiltrator: BTreeMap<SignalId, Via>,
    pub hacker: BTreeMap<SignalId, Via>,
}

impl Access {
    /// Both seats can touch every device by `via` (tests, and a sandbox view).
    pub fn everyone(def: &SignalNetworkDef, via: Via) -> Self {
        let all: BTreeMap<SignalId, Via> =
            def.devices.iter().map(|d| (d.id.clone(), via)).collect();
        Self {
            infiltrator: all.clone(),
            hacker: all,
        }
    }

    /// How `seat` can touch `device`, if it can.
    pub fn via(&self, seat: Seat, device: &SignalId) -> Option<Via> {
        match seat {
            Seat::Infiltrator => self.infiltrator.get(device).copied(),
            Seat::Hacker => self.hacker.get(device).copied(),
        }
    }

    /// Whether `seat` can touch `device`.
    pub fn can(&self, seat: Seat, device: &SignalId) -> bool {
        self.via(seat, device).is_some()
    }
}

/// The host's view of the world for one tick: the devices that are *on* — a
/// door open, a light lit, the vacuum on its route, a camera or sensor with
/// someone in it. Every device not listed is off.
///
/// It also says which devices **cannot operate at all** this tick — no supply,
/// damaged, isolated, or still warming up (ADR-0016). An inert device emits
/// nothing and ignores its inputs. The signal network stays the only owner of
/// *what* a device does; power only decides whether it can.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Readout {
    pub on: BTreeSet<SignalId>,
    /// Devices that cannot operate this tick.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub unpowered: BTreeSet<SignalId>,
}

impl Readout {
    /// Report one device as on for this tick.
    pub fn set(&mut self, device: &str) -> &mut Self {
        self.on.insert(device.into());
        self
    }

    /// Whether `device` is on this tick.
    pub fn is_on(&self, device: &SignalId) -> bool {
        self.on.contains(device)
    }

    /// Mark a device inert: it has no supply, is damaged or is still warming up.
    pub fn unpower(&mut self, device: &str) -> &mut Self {
        self.unpowered.insert(device.into());
        self
    }
}

/// A typed command the signal runtime consumes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum SignalCommand {
    /// Lay a wire. Made at its receiving end, so `by` must be able to touch
    /// `link.to`.
    Wire { by: Seat, link: LinkDef },
    /// Cut a wire, the building's own included, from its receiving end.
    Cut { by: Seat, link: LinkDef },
}

impl SignalCommand {
    /// The seat issuing the command.
    pub fn seat(&self) -> Seat {
        match self {
            SignalCommand::Wire { by, .. } | SignalCommand::Cut { by, .. } => *by,
        }
    }
}

/// Why a command was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum SignalDenyReason {
    /// The seat cannot touch this device from where it is.
    NoAccess { device: SignalId },
    /// The wire breaks a wiring rule (no input, input or output taken, loop).
    BadWire {
        problems: Vec<SignalValidationError>,
    },
    /// No wire joins these devices.
    NoSuchWire,
    /// A command named a device index the network does not have.
    NoSuchDevice { index: u16 },
    /// Not enough bandwidth for the work (host-checked).
    NoBandwidth,
    /// The infiltrator's hands are still busy at a panel (host-checked).
    Busy,
}

/// A typed event the signal runtime emits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum SignalEvent {
    Wired {
        link: LinkDef,
        by: Seat,
        cost: WorkCost,
    },
    Cut {
        link: LinkDef,
        by: Seat,
        cost: WorkCost,
    },
    Denied {
        by: Seat,
        reason: SignalDenyReason,
    },
    /// The signal on a door's input came on or went off: from next tick the
    /// door is held open, or no longer.
    Driven {
        device: SignalId,
        on: bool,
    },
    /// A wire flipped a light on or off.
    Switched {
        device: SignalId,
        on: bool,
    },
    /// A wire triggered the vacuum. The host routes it.
    VacuumRouted {
        vacuum: SignalId,
    },
    /// A wire sent a lift's car on to its next stop. The host moves it.
    LiftSent {
        lift: SignalId,
    },
}

/// One device's runtime state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceState {
    /// Identity of the device this state belongs to, so restore can confirm
    /// state-to-device correspondence instead of trusting vector order.
    /// `None` only in snapshots written before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<SignalId>,
    /// The signal on its input as of the last tick (always off without one).
    pub input: bool,
    /// Lights: lit, as the wiring last left it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on: bool,
    /// Impulse devices: whether the host last reported it on, so the next
    /// change can fire an impulse. `None` until the first tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was_on: Option<bool>,
}

/// The complete runtime state — pure serde, so a snapshot restores exactly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalState {
    pub tick: u64,
    pub devices: Vec<DeviceState>,
    /// Every wire, the building's first and then the players', in the order
    /// laid.
    pub links: Vec<LinkDef>,
}

impl SignalState {
    /// The state a fresh run starts in.
    pub fn initial(def: &SignalNetworkDef) -> Self {
        Self {
            tick: 0,
            devices: def
                .devices
                .iter()
                .map(|d| DeviceState {
                    id: Some(d.id.clone()),
                    on: d.start_on,
                    ..DeviceState::default()
                })
                .collect(),
            links: def.links.clone(),
        }
    }

    /// Whether device `i` has a wire into its input.
    pub fn is_driven(&self, def: &SignalNetworkDef, i: usize) -> bool {
        def.devices
            .get(i)
            .is_some_and(|d| self.links.iter().any(|l| l.to == d.id))
    }
}

/// A restorable snapshot: the definition plus the runtime state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalSnapshot {
    pub format: String,
    pub definition: SignalNetworkDef,
    pub state: SignalState,
}

/// The deterministic signal-network runtime.
#[derive(Debug, Clone)]
pub struct SignalSim {
    def: SignalNetworkDef,
    state: SignalState,
}

impl SignalSim {
    /// Start a run. Validates the definition first.
    pub fn new(def: SignalNetworkDef) -> Result<Self, Vec<SignalValidationError>> {
        def.ok()?;
        let state = SignalState::initial(&def);
        Ok(Self { def, state })
    }

    /// Restore a run from a snapshot, gating on its format tag, its shape and
    /// the legality of the wiring it carries.
    ///
    /// The state's wires are checked against each other with
    /// [`SignalNetworkDef::check_link`], the same predicate that gates a live
    /// `Wire` or `Cut`. That is deliberate: every wire the runtime accepts is
    /// legal against the wires already laid, so a snapshot whose wires do not
    /// satisfy it describes a run that could never have happened — one where
    /// two devices feed one input, a circuit loops, or a wire names a device
    /// that does not exist. [`SignalSim::step`] skips a link whose endpoints it
    /// cannot resolve, so such a snapshot would restore into a run that is
    /// quietly missing a circuit and nothing downstream would report it.
    pub fn restore(snapshot: SignalSnapshot) -> Result<Self, Vec<SignalValidationError>> {
        if snapshot.format != SIGNAL_SNAPSHOT_FORMAT {
            return Err(vec![SignalValidationError::UnsupportedSnapshotFormat {
                found: snapshot.format,
            }]);
        }
        snapshot.definition.ok()?;
        if snapshot.state.devices.len() != snapshot.definition.devices.len() {
            return Err(vec![SignalValidationError::UnsupportedSnapshotFormat {
                found: "state does not match its definition".into(),
            }]);
        }
        for (state, def) in snapshot
            .state
            .devices
            .iter()
            .zip(snapshot.definition.devices.iter())
        {
            if let Some(id) = &state.id {
                if id != &def.id {
                    return Err(vec![SignalValidationError::UnsupportedSnapshotFormat {
                        found: "device state identity does not match its definition".into(),
                    }]);
                }
            }
        }
        let links = &snapshot.state.links;
        for (i, link) in links.iter().enumerate() {
            let problems = snapshot.definition.check_link(&links[..i], link);
            if !problems.is_empty() {
                return Err(problems);
            }
        }
        Ok(Self {
            def: snapshot.definition,
            state: snapshot.state,
        })
    }

    /// A snapshot of the run.
    pub fn snapshot(&self) -> SignalSnapshot {
        SignalSnapshot {
            format: SIGNAL_SNAPSHOT_FORMAT.to_owned(),
            definition: self.def.clone(),
            state: self.state.clone(),
        }
    }

    /// The definition being played.
    pub fn definition(&self) -> &SignalNetworkDef {
        &self.def
    }

    /// The current state.
    pub fn state(&self) -> &SignalState {
        &self.state
    }

    /// One device's state, by id.
    pub fn device(&self, id: &str) -> Option<&DeviceState> {
        let i = self.def.index_of(&id.into())?;
        self.state.devices.get(i)
    }

    /// Apply one command under `access`, returning what it produced.
    pub fn apply(&mut self, cmd: &SignalCommand, access: &Access) -> Vec<SignalEvent> {
        self.state.apply(&self.def, cmd, access)
    }

    /// Advance one tick against the host's readout.
    pub fn step(&mut self, readout: &Readout) -> Vec<SignalEvent> {
        self.state.step(&self.def, readout)
    }
}

impl SignalState {
    /// Apply one command to this state under `def` — the entry point a host
    /// that embeds the state (Ghost Lobby's `RuntimeState`) uses.
    pub fn apply(
        &mut self,
        def: &SignalNetworkDef,
        cmd: &SignalCommand,
        access: &Access,
    ) -> Vec<SignalEvent> {
        let by = cmd.seat();
        let result = match cmd {
            SignalCommand::Wire { link, .. } => self.wire(def, by, link, access),
            SignalCommand::Cut { link, .. } => self.cut(def, by, link, access),
        };
        result.unwrap_or_else(|reason| vec![SignalEvent::Denied { by, reason }])
    }

    /// The price of working `link` at its receiving end, if `by` can.
    fn may_touch(
        def: &SignalNetworkDef,
        by: Seat,
        link: &LinkDef,
        access: &Access,
    ) -> Result<WorkCost, SignalDenyReason> {
        access
            .via(by, &link.to)
            .map(|via| def.tuning.cost(via))
            .ok_or_else(|| SignalDenyReason::NoAccess {
                device: link.to.clone(),
            })
    }

    fn wire(
        &mut self,
        def: &SignalNetworkDef,
        by: Seat,
        link: &LinkDef,
        access: &Access,
    ) -> Result<Vec<SignalEvent>, SignalDenyReason> {
        let problems = def.check_link(&self.links, link);
        if !problems.is_empty() {
            return Err(SignalDenyReason::BadWire { problems });
        }
        let cost = Self::may_touch(def, by, link, access)?;
        self.links.push(link.clone());
        Ok(vec![SignalEvent::Wired {
            link: link.clone(),
            by,
            cost,
        }])
    }

    fn cut(
        &mut self,
        def: &SignalNetworkDef,
        by: Seat,
        link: &LinkDef,
        access: &Access,
    ) -> Result<Vec<SignalEvent>, SignalDenyReason> {
        let i = self
            .links
            .iter()
            .position(|l| l == link)
            .ok_or(SignalDenyReason::NoSuchWire)?;
        let cost = Self::may_touch(def, by, link, access)?;
        let link = self.links.remove(i);
        Ok(vec![SignalEvent::Cut { link, by, cost }])
    }

    /// Every device's output right now, for frontends that draw live wires.
    pub fn outputs(&self, def: &SignalNetworkDef, readout: &Readout) -> Vec<bool> {
        def.devices
            .iter()
            .zip(&self.devices)
            .map(|(d, s)| {
                // A device without power emits nothing.
                if readout.unpowered.contains(&d.id) {
                    return false;
                }
                let on = readout.is_on(&d.id);
                match d.kind.output() {
                    OutputMode::Presence => on,
                    // What its input passes on, plus an impulse on a change.
                    OutputMode::Impulse => s.input || s.was_on.is_some_and(|was| was != on),
                }
            })
            .collect()
    }

    /// Advance this state one tick under `def`.
    pub fn step(&mut self, def: &SignalNetworkDef, readout: &Readout) -> Vec<SignalEvent> {
        let mut events = Vec::new();

        // 1. Every output, from the world and last tick's inputs.
        let outs = self.outputs(def, readout);
        for (d, s) in def.devices.iter().zip(&mut self.devices) {
            if d.kind.output() == OutputMode::Impulse {
                s.was_on = Some(readout.is_on(&d.id));
            }
        }

        // 2. Every input takes the output of the one wire into it.
        let mut signal = vec![false; def.devices.len()];
        for l in &self.links {
            if let (Some(f), Some(t)) = (def.index_of(&l.from), def.index_of(&l.to)) {
                signal[t] = outs[f];
            }
        }

        // 3. Inputs act.
        for (i, d) in def.devices.iter().enumerate() {
            let s = &mut self.devices[i];
            let (was, now) = (s.input, signal[i]);
            s.input = now;
            // Inert: nothing happens and a lit/dark state is kept. The input
            // history still follows the wire, so a signal held through an
            // outage does not fire when the supply returns.
            if readout.unpowered.contains(&d.id) {
                continue;
            }
            match d.kind.input() {
                Some(InputMode::Hold) if was != now => events.push(SignalEvent::Driven {
                    device: d.id.clone(),
                    on: now,
                }),
                Some(InputMode::Toggle) if now && !was => {
                    s.on = !s.on;
                    events.push(SignalEvent::Switched {
                        device: d.id.clone(),
                        on: s.on,
                    });
                }
                // Only an off-to-on change starts the route, and only from
                // the dock: a signal still on when the route ends, or one
                // that arrives mid-route, does not run it again.
                Some(InputMode::Trigger) if now && !was && !readout.is_on(&d.id) => {
                    events.push(if d.kind == SignalKind::Lift {
                        SignalEvent::LiftSent { lift: d.id.clone() }
                    } else {
                        SignalEvent::VacuumRouted {
                            vacuum: d.id.clone(),
                        }
                    });
                }
                _ => {}
            }
        }

        self.tick += 1;
        events
    }
}

/// A device addressed by its position in [`SignalNetworkDef::devices`] — how
/// a wire [`crate::scenario::Command`] names one, the way `NetNodeIndex`
/// names a graph node, so the command stays `Copy` and fixed-size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SignalIndex(pub u16);

/// The wire form of a [`SignalCommand`]: the same verbs with devices by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum SignalOp {
    Wire {
        by: Seat,
        from: SignalIndex,
        to: SignalIndex,
    },
    Cut {
        by: Seat,
        from: SignalIndex,
        to: SignalIndex,
    },
}

impl SignalOp {
    /// The seat issuing the op.
    pub fn seat(&self) -> Seat {
        match self {
            SignalOp::Wire { by, .. } | SignalOp::Cut { by, .. } => *by,
        }
    }

    /// Resolve device indices against `def`, or name the first bad index.
    pub fn resolve(&self, def: &SignalNetworkDef) -> Result<SignalCommand, SignalDenyReason> {
        let id = |i: SignalIndex| {
            def.devices
                .get(usize::from(i.0))
                .map(|d| d.id.clone())
                .ok_or(SignalDenyReason::NoSuchDevice { index: i.0 })
        };
        let link = |from, to| -> Result<LinkDef, SignalDenyReason> {
            Ok(LinkDef {
                from: id(from)?,
                to: id(to)?,
            })
        };
        Ok(match *self {
            SignalOp::Wire { by, from, to } => SignalCommand::Wire {
                by,
                link: link(from, to)?,
            },
            SignalOp::Cut { by, from, to } => SignalCommand::Cut {
                by,
                link: link(from, to)?,
            },
        })
    }
}
