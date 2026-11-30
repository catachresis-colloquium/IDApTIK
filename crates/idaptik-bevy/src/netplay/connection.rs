//! Bridge between Bevy's render thread and the shared IDApTIK live seat.
use crate::netplay::plugin::NetplayConfig;
use idaptik_core::scenario::{GhostLobbySim, command::Command, event::Event};
use idaptik_net::{
    live::{LiveConfig, LiveEnd, LiveFrontend, LiveStatus},
    lockstep::InputFeed,
};
use idaptik_tui::script::ScriptFile;
use std::{sync::mpsc, time::Duration};
use tokio::sync::oneshot;

pub(crate) enum Update {
    Status(String),
    Frame {
        sim: Box<GhostLobbySim>,
        events: Vec<Event>,
        history: bool,
    },
    Live(LiveStatus),
}

struct Frontend {
    commands: mpsc::Receiver<Command>,
    view: mpsc::SyncSender<Update>,
}

impl InputFeed for Frontend {
    fn commands_for(&mut self, _: u64) -> Vec<Command> {
        self.commands.try_iter().collect()
    }
}

impl Frontend {
    fn render(&self, sim: &GhostLobbySim, events: &[Event], history: bool) -> bool {
        self.view
            .send(Update::Frame {
                sim: Box::new(sim.clone()),
                events: events.to_vec(),
                history,
            })
            .is_ok()
    }
}

impl LiveFrontend for Frontend {
    fn frame(&mut self, sim: &GhostLobbySim, events: &[Event]) -> bool {
        self.render(sim, events, false)
    }
    fn history(&mut self, sim: &GhostLobbySim, events: &[Event]) {
        self.render(sim, events, true);
    }
    fn status(&mut self, status: LiveStatus) {
        let _ = self.view.send(Update::Live(status));
    }
}

pub(crate) fn spawn(
    config: NetplayConfig,
    script: ScriptFile,
    commands: mpsc::Receiver<Command>,
    view: mpsc::SyncSender<Update>,
    cancel: oneshot::Receiver<()>,
) {
    std::thread::spawn(move || {
        let cfg = LiveConfig {
            session_id: config.session,
            role: config.role,
            input_delay: config.input_delay,
            join_timeout: Duration::from_secs(120),
            grace: Duration::from_secs(5),
            rejoin_window: Duration::from_secs(120),
            tick: Duration::from_secs_f64(1.0 / crate::driver::SIM_HZ),
            die_at_step: None,
            rejoin: config.rejoin,
        };
        let mut frontend = Frontend { commands, view };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let result = match runtime {
            Ok(runtime) => runtime.block_on(async {
                tokio::select! {
                    _ = cancel => None,
                    end = idaptik_net::host::play(&config.relay_url, &config.private, &cfg, &script, &mut frontend) => Some(end)
                }
            }),
            Err(err) => {
                let _ = frontend.view.send(Update::Status(format!("Network runtime: {err}")));
                return;
            }
        };
        let message = match result {
            None => return,
            Some(Err(err)) => format!("Session failed: {err}"),
            Some(Ok(LiveEnd::Completed(end))) => match end.peer_digest_match {
                Some(true) => "Completed — peer logs match".into(),
                Some(false) => "Completed with different peer logs".into(),
                None => "Completed locally — peer digest unavailable".into(),
            },
            Some(Ok(LiveEnd::PeerGone { .. })) => "Peer disconnected".into(),
            Some(Ok(LiveEnd::NoPeer)) => "Timed out waiting for peer or resync".into(),
            Some(Ok(LiveEnd::Quit { .. } | LiveEnd::DiedOnPurpose)) => "Disconnected".into(),
        };
        let _ = frontend.view.send(Update::Status(message));
    });
}
