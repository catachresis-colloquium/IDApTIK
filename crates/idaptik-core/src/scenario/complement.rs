//! Single-player AI complement groundwork (#334/#336).
//!
//! Deterministic hacker-seat complement: pivots once, then asks for a door
//! hold when the infiltrator approaches a closed door, after a configured
//! human-paced delay. It emits only existing hacker `Command`s, never
//! infiltrator movement, and never tries a mechanically gated door before
//! its key is read. Distraction/mistake character and the infiltrator-seat
//! policy are later slices; this is groundwork, not a claimed flippable seat.

use crate::scenario::command::{Command, PivotTarget};
use crate::scenario::definition::ScenarioDefinition;
use crate::scenario::state::RuntimeState;
use crate::scenario::tuning::ActionKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComplementConfig {
    pub reaction_ticks: u32,
    pub door_cooldown_ticks: u32,
}

impl Default for ComplementConfig {
    fn default() -> Self {
        Self {
            reaction_ticks: 45,
            door_cooldown_ticks: 90,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HackerComplement {
    config: ComplementConfig,
    pivoted: bool,
    since_ask: u32,
    near_ticks: u32,
}

impl HackerComplement {
    pub fn new(config: ComplementConfig) -> Self {
        Self {
            config,
            pivoted: false,
            since_ask: u32::MAX,
            near_ticks: 0,
        }
    }

    pub fn commands(&mut self, def: &ScenarioDefinition, state: &RuntimeState) -> Vec<Command> {
        self.since_ask = self.since_ask.saturating_add(1);
        if !self.pivoted {
            self.pivoted = true;
            return vec![Command::Pivot {
                target: PivotTarget::Bridge,
            }];
        }
        let cx = state.player.x + def.player.w / 2.0;
        let near_closed = state.doors.iter().any(|d| {
            (d.x - cx).abs() < 70.0
                && d.open <= 0.0
                && !d.unlocked
                && !def.gates.iter().any(|g| {
                    g.door == d.id && !state.gates.iter().any(|s| s.id == g.id && s.unlocked)
                })
        });
        if near_closed {
            self.near_ticks = self.near_ticks.saturating_add(1);
        } else {
            self.near_ticks = 0;
        }
        if near_closed
            && self.near_ticks >= self.config.reaction_ticks
            && self.since_ask >= self.config.door_cooldown_ticks
        {
            self.since_ask = 0;
            self.near_ticks = 0;
            return vec![Command::Uplink {
                kind: ActionKind::Door,
            }];
        }
        Vec::new()
    }
}
