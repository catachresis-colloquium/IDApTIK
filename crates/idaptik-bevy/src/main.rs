//! `idaptik-bevy`: the Bevy evaluation frontend for the Ghost Lobby scenario
//! (ADR-0003) — a side-on 2.5D cross-section of the building over
//! [`idaptik_core`]'s `GhostLobbySim`, driven from the same `Command`/`Event`
//! wire API as the TUI.
//!
//! Local mode usage:
//!   cargo run -p idaptik-bevy [-- --seed N --difficulty story|standard|operator --reduced-motion]
//!   cargo run -p idaptik-bevy -- --package fixtures/ums/two-storey.idaptik-package.json
//!
//! Multiplayer mode usage:
//!   cargo run -p idaptik-bevy -- --host [--role infiltrator|hacker] [--session NAME] [--url URL]
//!   cargo run -p idaptik-bevy -- --join HOST [--role infiltrator|hacker] [--session NAME] [--url URL]
//!
//! On Linux, Bevy needs system libraries — install them with
//! `just bevy-linux-deps`.

use bevy::prelude::*;
use clap::Parser;
use idaptik_bevy::FrontendPlugin;
use idaptik_bevy::driver::SimDriverPlugin;
use idaptik_core::RunConfig;
use idaptik_core::scenario::DifficultyId;
use std::path::PathBuf;

/// IDApTIK Bevy frontend - local or multiplayer mode
#[derive(Parser, Debug)]
#[command(name = "idaptik-bevy")]
#[command(about = "Bevy frontend for IDApTIK - local or multiplayer mode")]
#[command(
    after_help = "Note: Multiplayer requires a relay server running on the specified port (default: 1984 via IDAPTIK_PORT env var)"
)]
struct Cli {
    /// Run in local single-player mode (default)
    #[arg(long, default_value_t = true, conflicts_with_all = ["host", "join"])]
    local: bool,

    /// Host a multiplayer session
    #[arg(long, conflicts_with_all = ["local", "join"])]
    host: bool,

    /// Join a multiplayer session at the given host address
    #[arg(long, value_name = "HOST", conflicts_with_all = ["local", "host"])]
    join: Option<String>,

    /// Join the current mission using this device's saved pairing.
    #[arg(long, value_name = "PROFILE", conflicts_with_all = ["local", "host", "join", "role", "url", "invite", "rejoin", "script", "input_delay", "seed", "difficulty", "reduced_motion", "powered", "unwired", "package"])]
    paired: Option<PathBuf>,

    /// Your role in multiplayer: infiltrator or hacker
    #[arg(long, value_name = "ROLE", default_value = "infiltrator")]
    role: idaptik_net::envelope::Role,

    /// Session ID to join or host (default: ghost-lobby)
    #[arg(long, value_name = "NAME")]
    session: Option<String>,

    /// Relay URL (default: ws://127.0.0.1:1984/voice/websocket, or use IDAPTIK_PORT)
    #[arg(long, value_name = "URL")]
    url: Option<String>,

    #[command(flatten)]
    private: idaptik_net::host::PrivateOptions,

    /// Resume this seat with the credential saved beside its invite.
    #[arg(long)]
    rejoin: bool,

    /// Path to script file (default: fixtures/session_relay/versus_script.json)
    #[arg(long, value_name = "PATH")]
    script: Option<PathBuf>,

    /// Input delay in ticks for delay-lockstep (default: 3)
    #[arg(long, default_value_t = 3)]
    input_delay: u64,

    /// Random seed for the run
    #[arg(long)]
    seed: Option<u32>,

    /// Difficulty level: story, standard, or operator
    #[arg(long)]
    difficulty: Option<String>,

    /// Reduce motion effects
    #[arg(long)]
    reduced_motion: bool,

    /// Play the local Ghost Lobby with its electrical network.
    #[arg(long, conflicts_with_all = ["host", "join", "unwired"])]
    powered: bool,

    /// Play the canonical Ghost Lobby without its signal network
    #[arg(long)]
    unwired: bool,

    /// Play the floor in a UMS game package (e.g. the generated two-storey
    /// building), wired and decked out for play
    #[arg(long, value_name = "FILE", conflicts_with_all = ["host", "join", "powered", "unwired"])]
    package: Option<PathBuf>,
}

fn main() -> AppExit {
    let cli = Cli::parse();

    // Determine if we're in multiplayer mode
    use idaptik_bevy::netplay::NetplayPlugin;
    let netplay = if let Some(profile) = &cli.paired {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(err) => {
                eprintln!("Cannot start paired networking: {err}");
                return AppExit::error();
            }
        };
        match runtime.block_on(idaptik_net::paired::PairedRun::open(
            profile,
            cli.session.as_deref(),
        )) {
            Ok(run) => Some(NetplayPlugin::paired(run)),
            Err(err) => {
                eprintln!("Cannot open the paired seat: {err}");
                return AppExit::error();
            }
        }
    } else if cli.host || cli.join.is_some() {
        Some(NetplayPlugin::new(make_netplay_config(&cli)))
    } else {
        None
    };

    // Build RunConfig from CLI
    let (cfg, seed) = make_run_config(cli.seed, cli.difficulty.clone(), cli.reduced_motion);
    let floor = match cli.package.as_deref().map(load_floor).transpose() {
        Ok(floor) => floor,
        Err(e) => {
            eprintln!("error: {e}");
            return AppExit::error();
        }
    };
    let title = floor.as_ref().map_or_else(
        || "IDApTIK — Envelope 001: Ghost Lobby".to_owned(),
        |def| format!("IDApTIK — {}", def.name),
    );

    let window_plugin = WindowPlugin {
        primary_window: Some(Window {
            title,
            ..Default::default()
        }),
        ..Default::default()
    };

    let mut app = App::new();
    // This frontend enables Bevy's 2D and UI feature sets only. Add the audio
    // feature and plugin deliberately when gameplay sound ships.
    app.add_plugins(DefaultPlugins.set(window_plugin));

    if let Some(plugin) = netplay {
        // Multiplayer mode
        app.add_plugins(plugin);
    } else {
        // Local mode
        if cli.powered {
            app.add_plugins(move |app: &mut App| {
                SimDriverPlugin::install_floor(
                    app,
                    idaptik_core::scenario::power::test_floor::powered_ghost_lobby(),
                    cfg,
                    seed,
                );
            });
        } else {
            app.add_plugins(SimDriverPlugin {
                cfg,
                seed,
                wired: !cli.unwired,
                floor,
            });
        }
        // In the background, redraw ten times a second, not sixty: the sim's
        // fixed timestep catches up, so play is unaffected, but the game stops
        // competing with whatever you switched to.
        app.insert_resource(bevy::winit::WinitSettings {
            focused_mode: bevy::winit::UpdateMode::Continuous,
            unfocused_mode: bevy::winit::UpdateMode::reactive_low_power(
                std::time::Duration::from_millis(100),
            ),
        });
        app.add_plugins(FrontendPlugin);

        // The Evil Weevil guard brain, opt-in behind the `weevil` feature.
        // The profile and seed come from the environment so a player can
        // compare the kernel against the classic FSM without a rebuild.
        #[cfg(feature = "weevil")]
        app.add_plugins(idaptik_bevy::guard_weevil::GuardBrainPlugin::for_profile(
            std::env::var("IDAPTIK_WEEVIL_PROFILE").unwrap_or_else(|_| "cautious-sentry".into()),
            std::env::var("IDAPTIK_WEEVIL_SEED")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(7),
        ));
    }

    app.run()
}

/// The floor a game package carries, readied for play: the package is
/// checked against the contract this game speaks, then given the wiring and
/// the van deck it does not carry.
fn load_floor(
    path: &std::path::Path,
) -> Result<idaptik_core::scenario::ScenarioDefinition, String> {
    let json = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let loaded = idaptik_core::package::load_package(&json)
        .map_err(|e| format!("{}: not a package this game plays: {e:?}", path.display()))?;
    Ok(idaptik_core::scenario::signal::ghost_lobby_wiring::ready_to_play(loaded.package.scenario))
}

/// Create NetplayConfig from CLI arguments
fn make_netplay_config(cli: &Cli) -> idaptik_bevy::netplay::NetplayConfig {
    use idaptik_bevy::netplay::NetplayMode;

    let port = std::env::var("IDAPTIK_PORT").unwrap_or_else(|_| "1984".into());
    let host = cli.join.as_deref().unwrap_or("127.0.0.1");
    let scheme = if cli.private.invite.is_some() {
        "wss"
    } else {
        "ws"
    };
    let default_url = relay_url(scheme, host, &port);

    idaptik_bevy::netplay::NetplayConfig {
        mode: if cli.host {
            NetplayMode::Host
        } else {
            NetplayMode::Join {
                host: cli.join.clone().unwrap_or_else(|| "127.0.0.1".into()),
            }
        },
        role: cli.role,
        rejoin: cli.rejoin,
        private: cli.private.clone(),
        session: cli.session.clone().unwrap_or_else(|| "ghost-lobby".into()),
        relay_url: cli.url.clone().unwrap_or(default_url),
        script_path: cli
            .script
            .clone()
            .unwrap_or_else(|| PathBuf::from("fixtures/session_relay/versus_script.json")),
        input_delay: cli.input_delay,
    }
}

fn relay_url(scheme: &str, host: &str, default_port: &str) -> String {
    let authority = if let Ok(ip) = host.parse::<std::net::Ipv6Addr>() {
        format!("[{ip}]:{default_port}")
    } else if host
        .rsplit_once(':')
        .is_some_and(|(_, port)| port.parse::<u16>().is_ok())
    {
        host.to_owned()
    } else {
        format!("{host}:{default_port}")
    };
    format!("{scheme}://{authority}/voice/websocket")
}

/// Build RunConfig and seed from CLI arguments
fn make_run_config(
    seed: Option<u32>,
    difficulty: Option<String>,
    reduced_motion: bool,
) -> (RunConfig, u32) {
    let mut cfg = RunConfig::standard();
    let seed = seed.unwrap_or(123456u32);

    if let Some(d) = difficulty {
        cfg.difficulty = match d.as_str() {
            "story" => DifficultyId::Story,
            "standard" => DifficultyId::Standard,
            "operator" => DifficultyId::Operator,
            other => {
                eprintln!("warning: unknown difficulty '{}', using standard", other);
                DifficultyId::Standard
            }
        };
    }

    if reduced_motion {
        cfg.reduced_motion = true;
    }

    (cfg, seed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn join_preserves_explicit_ports_and_brackets_ipv6() {
        for (host, expected) in [
            ("localhost", "localhost:1984"),
            ("127.0.0.1:4000", "127.0.0.1:4000"),
            ("::1", "[::1]:1984"),
            ("[::1]:4443", "[::1]:4443"),
        ] {
            assert_eq!(
                relay_url("ws", host, "1984"),
                format!("ws://{expected}/voice/websocket")
            );
        }
    }
}
