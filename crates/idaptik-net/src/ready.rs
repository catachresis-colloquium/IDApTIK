//! Gate the first simulation tick on two explicitly ready seats in this incarnation.
use crate::{
    envelope::{HELLO_TAG, Hello, Role, event_tag},
    error::NetError,
    live::{LiveConfig, LiveFrontend, LiveStatus},
    phoenix::PhoenixClient,
    session::push_control,
    transport::SessionTransport,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::Instant;

pub(crate) const PROTOCOL: u64 = 3;
pub(crate) const TAG: &str = "net:lobby";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    Offer,
    Ready,
    Start,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Message {
    event: String,
    role: Role,
    infiltrator: [u8; 16],
    hacker: [u8; 16],
    start_tick: u64,
    action: Action,
}

impl Message {
    fn from_pair(own: &Hello, other: &Hello, action: Action) -> Result<Self, NetError> {
        let a = own.lobby_nonce.ok_or_else(missing_nonce)?;
        let b = other.lobby_nonce.ok_or_else(missing_nonce)?;
        if a == b {
            return Err(missing_nonce());
        }
        let (infiltrator, hacker) = if own.role == Role::Infiltrator {
            (a, b)
        } else {
            (b, a)
        };
        Ok(Self {
            event: TAG.into(),
            role: own.role,
            infiltrator,
            hacker,
            start_tick: 0,
            action,
        })
    }

    pub(crate) fn matches(&self, own: &Hello, other: &Hello) -> bool {
        let Ok(pair) = Self::from_pair(own, other, self.action) else {
            return false;
        };
        self.event == TAG
            && self.role == other.role
            && other.role != own.role
            && self.start_tick == 0
            && self.infiltrator == pair.infiltrator
            && self.hacker == pair.hacker
    }

    pub(crate) fn offer(&self) -> bool {
        self.action == Action::Offer
    }
}

fn missing_nonce() -> NetError {
    NetError::Protocol("invalid interactive lobby challenge".into())
}

#[derive(Default)]
struct Readiness {
    local: bool,
    peer: bool,
    sent_start: bool,
    received_start: bool,
}

impl Readiness {
    fn receive(&mut self, action: Action) {
        match action {
            Action::Ready => self.peer = true,
            Action::Start if self.peer => self.received_start = true,
            _ => {}
        }
    }
    fn started(&self) -> bool {
        self.local && self.peer && self.sent_start && self.received_start
    }
}

pub(crate) async fn wait<T: SessionTransport, F: LiveFrontend>(
    client: &mut PhoenixClient<T>,
    cfg: &LiveConfig,
    own: &Hello,
    fe: &mut F,
    mut peer: Option<Hello>,
) -> Result<(), NetError> {
    let mut ready = Readiness::default();
    let mut shown = None;
    let deadline = Instant::now() + cfg.join_timeout;
    if let Some(other) = &peer {
        push_control(client, &Message::from_pair(own, other, Action::Offer)?).await?;
    }
    loop {
        let status = if peer.is_some() {
            LiveStatus::Lobby {
                local_ready: ready.local,
                peer_ready: ready.peer,
            }
        } else {
            LiveStatus::WaitingForPeer
        };
        if shown != Some(status) {
            fe.status(status);
            fe.notice();
            shown = Some(status);
        }
        let enter = fe.lobby_input()?;
        if let Some(other) = &peer {
            if enter && !ready.local {
                push_control(client, &Message::from_pair(own, other, Action::Ready)?).await?;
                ready.local = true;
            }
            if ready.local && ready.peer && !ready.sent_start {
                push_control(client, &Message::from_pair(own, other, Action::Start)?).await?;
                ready.sent_start = true;
            }
            if ready.started() {
                return Ok(());
            }
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(NetError::Timeout("both seats to acknowledge tick zero"));
        }
        let Some(b) = client
            .next_broadcast(remaining.min(Duration::from_millis(40)))
            .await?
        else {
            continue;
        };
        match b.event.as_str() {
            "peer_joined" => push_control(client, own).await?,
            "peer_left" => {
                peer = None;
                ready = Readiness::default();
            }
            "event" => {
                match event_tag(&b.payload) {
                    Some(HELLO_TAG) => {
                        let h: Hello = serde_json::from_value(b.payload)
                            .map_err(|_| NetError::Protocol("invalid lobby hello".into()))?;
                        if h.role == own.role {
                            continue;
                        }
                        if !own.compatible_with(&h) || h.lobby_nonce.is_none() {
                            return Err(NetError::Session("both interactive seats need the same ready-lobby build and mission".into()));
                        }
                        if peer.as_ref().is_none_or(|p| p.lobby_nonce != h.lobby_nonce) {
                            ready = Readiness::default();
                            push_control(client, own).await?;
                            push_control(client, &Message::from_pair(own, &h, Action::Offer)?)
                                .await?;
                            peer = Some(h);
                        }
                    }
                    Some(TAG) => {
                        if let Some(other) = &peer
                            && let Ok(m) = serde_json::from_value::<Message>(b.payload)
                            && m.matches(own, other)
                        {
                            ready.receive(m.action);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idaptik_tui::script::ScriptFile;

    fn seat(role: Role, nonce: u8) -> Hello {
        let mission: ScriptFile = serde_json::from_str(r#"{"seed":7,"max_ticks":150}"#).unwrap();
        let mut hello = Hello::new(role, &mission, 0);
        hello.proto = PROTOCOL;
        hello.lobby_nonce = Some([nonce; 16]);
        hello
    }

    #[test]
    fn acknowledgements_bind_the_current_two_incarnations_role_and_tick_zero() {
        let left = seat(Role::Infiltrator, 1);
        let right = seat(Role::Hacker, 2);
        let mut ready = Message::from_pair(&right, &left, Action::Ready).unwrap();
        assert!(ready.matches(&left, &right));
        assert!(!ready.matches(&left, &seat(Role::Hacker, 3)));
        assert!(!ready.matches(&seat(Role::Infiltrator, 3), &right));
        assert!(!ready.matches(&right, &left));
        ready.start_tick = 1;
        assert!(!ready.matches(&left, &right));
        assert!(Message::from_pair(&left, &seat(Role::Hacker, 1), Action::Ready).is_err());
    }

    #[test]
    fn duplicate_readiness_and_early_starts_cannot_release_the_clock() {
        let mut r = Readiness::default();
        r.receive(Action::Start);
        r.receive(Action::Ready);
        r.receive(Action::Ready);
        assert!(!r.started());
        r.local = true;
        r.sent_start = true;
        assert!(!r.started());
        r.receive(Action::Start);
        assert!(r.started());
        r.receive(Action::Start);
        assert!(r.started());
    }
}
