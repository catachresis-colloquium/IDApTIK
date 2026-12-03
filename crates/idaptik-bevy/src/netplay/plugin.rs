//! Render and input adapter for the shared network simulation.
use super::connection::{self, Update as SeatUpdate};
use crate::driver::{CommandQueue, SimState, VisualBuffers};
use bevy::prelude::*;
use idaptik_core::scenario::{command::Command, event::Event as SimEvent};
use idaptik_net::{envelope::Role, host::PrivateOptions, live::LiveStatus, paired::PairedRun};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::AtomicBool, mpsc},
};
use tokio::sync::oneshot;

/// Mode for netplay: hosting a new session or joining an existing one.
#[derive(Debug, Clone)]
pub enum NetplayMode {
    /// Host a new multiplayer session
    Host,
    /// Join an existing multiplayer session
    Join {
        /// Address of the host to join
        host: String,
    },
}

/// Configuration for the netplay plugin.
#[derive(Debug, Clone, Resource)]
pub struct NetplayConfig {
    /// Host or join mode
    pub mode: NetplayMode,
    /// Player's role in the session
    pub role: Role,
    /// Session ID to join/host
    pub session: String,
    /// Relay WebSocket URL
    pub relay_url: String,
    /// Path to the script file
    pub script_path: PathBuf,
    /// Input delay in ticks for delay-lockstep
    pub input_delay: u64,
    pub private: PrivateOptions,
    pub rejoin: bool,
}

#[derive(Resource)]
pub struct NetplayState {
    status: String,
    pub(crate) live: bool,
    pub(crate) in_lobby: bool,
    pub(crate) ready: Arc<AtomicBool>,
    pub(crate) reconcile_buttons: bool,
    pub(crate) role: Role,
    pub(crate) commands: mpsc::Sender<Command>,
    updates: Mutex<mpsc::Receiver<SeatUpdate>>,
    // Drop cancels the worker even when it is waiting for TLS or for a peer.
    _cancel: oneshot::Sender<()>,
}

pub(crate) enum SeatSource {
    Explicit(NetplayConfig),
    Paired(Box<PairedRun>),
}

pub struct NetplayPlugin {
    source: Mutex<Option<SeatSource>>,
}

impl NetplayPlugin {
    pub fn new(config: NetplayConfig) -> Self {
        Self {
            source: Mutex::new(Some(SeatSource::Explicit(config))),
        }
    }

    pub fn paired(run: PairedRun) -> Self {
        Self {
            source: Mutex::new(Some(SeatSource::Paired(Box::new(run)))),
        }
    }
}

impl Plugin for NetplayPlugin {
    fn build(&self, app: &mut App) {
        let source = self
            .source
            .lock()
            .expect("network seat")
            .take()
            .expect("one network worker owns the seat");
        let (role, script) = match &source {
            SeatSource::Explicit(config) => (
                config.role,
                idaptik_tui::headless::load(&config.script_path)
                    .expect("multiplayer script must load"),
            ),
            SeatSource::Paired(run) => (run.role, run.mission().clone()),
        };
        let sim = idaptik_tui::headless::build(&script).expect("multiplayer scenario must build");
        let state = SimState::from_sim(sim);
        let visual = VisualBuffers::primed(&state.sim);
        let (commands, inputs) = mpsc::channel();
        let (view, updates) = mpsc::sync_channel(4);
        let (stop, cancel) = oneshot::channel();
        let ready = Arc::new(AtomicBool::new(false));
        connection::spawn(source, script, inputs, view, ready.clone(), cancel);
        app.insert_resource(NetplayState {
            status: "Connecting…".into(),
            live: false,
            reconcile_buttons: false,
            role,
            in_lobby: false,
            ready,
            commands,
            updates: Mutex::new(updates),
            _cancel: stop,
        })
        .init_resource::<CommandQueue>()
        .insert_resource(state)
        .insert_resource(Time::<Fixed>::from_hz(crate::driver::SIM_HZ))
        .insert_resource(visual)
        .add_plugins(crate::FrontendRenderPlugin)
        .add_systems(Startup, setup_connection_status_ui)
        .add_systems(PreUpdate, receive_updates)
        .add_systems(
            Update,
            (super::input::capture_lockstep_input, render_status_system),
        );
    }
}

fn receive_updates(
    mut state: ResMut<NetplayState>,
    mut render: ResMut<SimState>,
    mut queue: ResMut<CommandQueue>,
    mut visual: ResMut<VisualBuffers>,
) {
    loop {
        let next = state.updates.get_mut().expect("render receiver").try_recv();
        let Ok(update) = next else {
            break;
        };
        match update {
            SeatUpdate::Status(message) => {
                state.status = message;
                state.in_lobby = false;
                state.live = false;
            }
            SeatUpdate::Live(status) => {
                let live = status == LiveStatus::Live;
                if live && !state.live {
                    state.reconcile_buttons = true;
                }
                state.live = live;
                state.in_lobby = matches!(
                    status,
                    LiveStatus::Lobby {
                        local_ready: false,
                        ..
                    }
                );
                state.status = match status {
                    LiveStatus::Lobby {
                        local_ready,
                        peer_ready,
                    } => {
                        state.status = format!(
                            "Mission clock stopped. You: {}. Partner: {}.",
                            if local_ready {
                                "Ready"
                            } else {
                                "press Enter when ready"
                            },
                            if peer_ready { "Ready" } else { "preparing" }
                        );
                        continue;
                    }
                    LiveStatus::WaitingForPeer => "Waiting for peer…",
                    LiveStatus::Live => "Connected",
                    LiveStatus::PeerLost => "Peer lost — waiting for rejoin…",
                    LiveStatus::Resyncing => "Resynchronising…",
                }
                .into();
            }
            SeatUpdate::Frame {
                sim,
                events,
                history,
            } => {
                if history || sim.is_paused() != render.sim.is_paused() {
                    queue.paused = sim.is_paused();
                }
                if history {
                    render.mirror_lockstep_history(&sim, &events);
                    *visual = VisualBuffers::primed(&sim);
                } else {
                    visual.commit(
                        &sim,
                        events
                            .iter()
                            .any(|event| matches!(event, SimEvent::Restarted { .. })),
                    );
                    render.mirror_lockstep_tick(&sim, &events);
                }
            }
        }
    }
}

/// Marker component for connection status UI
#[derive(Component)]
pub struct ConnectionStatusUi;

/// Text formatting for connection status
fn status_text() -> (TextFont, TextColor) {
    (TextFont::from_font_size(14.0), TextColor(Color::WHITE))
}

/// Setup connection status UI
fn setup_connection_status_ui(mut commands: Commands) {
    commands
        .spawn((
            ConnectionStatusUi,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                right: Val::Px(10.0),
                width: Val::Auto,
                height: Val::Auto,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(6.0)),
                ..Default::default()
            },
            BackgroundColor(Color::srgb(0.1, 0.1, 0.12)),
            Visibility::Visible,
        ))
        .with_children(|parent| {
            // Status label
            parent.spawn((Text::new("Status: "), status_text()));
            // Status text (will be updated dynamically)
            parent.spawn((
                ConnectionStatusText,
                Text::new("Disconnected"),
                status_text(),
            ));
        });
}

/// Marker component for the status text
#[derive(Component)]
pub struct ConnectionStatusText;

fn render_status_system(
    state: Res<NetplayState>,
    mut labels: Query<&mut Text, With<ConnectionStatusText>>,
) {
    for mut label in &mut labels {
        if label.0 != state.status {
            label.0.clone_from(&state.status);
        }
    }
}

#[cfg(test)]
pub(super) fn input_test_app(
    role: Role,
) -> (App, mpsc::Receiver<Command>, mpsc::Sender<SeatUpdate>) {
    let (commands, inputs) = mpsc::channel();
    let (frames, updates) = mpsc::channel();
    let (stop, _) = oneshot::channel();
    let mut app = App::new();
    app.insert_resource(NetplayState {
        status: String::new(),
        live: true,
        in_lobby: false,
        ready: Arc::new(AtomicBool::new(false)),
        reconcile_buttons: false,
        role,
        commands,
        updates: Mutex::new(updates),
        _cancel: stop,
    })
    .init_resource::<CommandQueue>()
    .init_resource::<ButtonInput<KeyCode>>()
    .add_systems(Update, super::input::capture_lockstep_input);
    let render = SimState::new(idaptik_core::RunConfig::standard(), 7).expect("valid test lobby");
    app.insert_resource(VisualBuffers::primed(&render.sim))
        .insert_resource(render)
        .add_systems(PreUpdate, receive_updates);
    (app, inputs, frames)
}
