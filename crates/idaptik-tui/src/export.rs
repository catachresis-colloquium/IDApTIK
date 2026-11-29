//! The three Exchange-House-style JSON export surfaces: definition, runtime
//! snapshot, and after-action debrief.

use idaptik_core::RunConfig;
use idaptik_core::scenario::{GhostLobbySim, ScenarioDefinition};
use idaptik_tui::headless::{load, simulate};
use std::path::Path;

/// Which export surface to print.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum ExportKind {
    Definition,
    Snapshot,
    Debrief,
    /// The same player-facing event text shown by the interactive frontends.
    Log,
}

/// Print the requested export surface. If `script` is given it is run first so
/// the snapshot/debrief reflect the finished run.
pub fn run(
    kind: ExportKind,
    script: Option<&Path>,
    cfg: RunConfig,
    seed: u32,
    floor: ScenarioDefinition,
) -> Result<(), String> {
    let (sim, events) = match script {
        Some(p) => {
            let s = load(p)?;
            simulate(&s)?
        }
        None => {
            let mut sim = GhostLobbySim::new(floor, cfg, seed)
                .map_err(|e| format!("invalid scenario: {e:?}"))?;
            let events = sim.drain_events();
            (sim, events)
        }
    };
    let json = match kind {
        ExportKind::Log => serde_json::to_string_pretty(
            &events
                .iter()
                .filter_map(|e| idaptik_core::scenario::log_view(e, 0, 0.0).map(|line| line.text))
                .collect::<Vec<_>>(),
        ),
        ExportKind::Definition => serde_json::to_string_pretty(&sim.definition_export()),
        ExportKind::Snapshot => serde_json::to_string_pretty(&sim.snapshot()),
        ExportKind::Debrief => serde_json::to_string_pretty(&sim.debrief_export()),
    }
    .map_err(|e| format!("serialize: {e}"))?;
    println!("{json}");
    Ok(())
}
