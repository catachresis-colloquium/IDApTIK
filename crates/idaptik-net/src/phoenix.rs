//! IDApTIK's transport/error adapter around the canonical Burble Phoenix
//! Channels client.
//!
//! The game state machines keep depending on [`SessionTransport`] and
//! [`NetError`], while Phoenix V2 framing, reply correlation, broadcast
//! buffering, topic filtering, and heartbeats are supplied by
//! `burble-client`. This keeps the game independent of the concrete socket
//! without maintaining a second protocol implementation.

use crate::envelope::{Role, Seat, decode_command, seat_for};
use crate::error::NetError;
use crate::transport::SessionTransport;
use serde_json::{Value, json};

use std::time::Duration;

const LEGACY_PROTOCOL: &str = "legacy-json-v1";

pub use burble_client::Broadcast;

struct TransportAdapter<T>(T);

impl<T: SessionTransport> burble_client::TextTransport for TransportAdapter<T> {
    async fn send_text(&mut self, text: String) -> Result<(), burble_client::Error> {
        self.0
            .send_text(text)
            .await
            .map_err(|error| burble_client::Error::Transport(Box::new(error)))
    }

    async fn recv_text(&mut self) -> Result<Option<String>, burble_client::Error> {
        self.0
            .recv_text()
            .await
            .map_err(|error| burble_client::Error::Transport(Box::new(error)))
    }

    async fn close(&mut self) -> Result<(), burble_client::Error> {
        self.0
            .close()
            .await
            .map_err(|error| burble_client::Error::Transport(Box::new(error)))
    }
}

/// A live game consumes the same control messages on each negotiated transport.
pub struct PhoenixClient<T: SessionTransport> {
    channel: Channel<T>,
}

enum Channel<T: SessionTransport> {
    Text {
        inner: burble_client::PhoenixClient<TransportAdapter<T>>,
        scope: Option<(String, String)>,
    },
    Journal {
        session: Box<burble_client::session::Session<burble_client::WebSocketTransport>>,
        last_record: Option<burble_client::session::Position>,
    },
}

impl<T: SessionTransport> PhoenixClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            channel: Channel::Text {
                inner: burble_client::PhoenixClient::new(TransportAdapter(transport)),
                scope: None,
            },
        }
    }

    pub(crate) fn from_journal(
        session: burble_client::session::Session<burble_client::WebSocketTransport>,
    ) -> Self {
        Self {
            channel: Channel::Journal {
                session: Box::new(session),
                last_record: None,
            },
        }
    }

    pub async fn join(&mut self, topic: &str, params: Value) -> Result<Value, NetError> {
        match &mut self.channel {
            Channel::Text { inner, .. } => Ok(inner.join(topic, params).await?),
            Channel::Journal { .. } => Err(NetError::Session("session already joined".into())),
        }
    }

    pub async fn join_legacy_game(&mut self, session: &str, role: Role) -> Result<(), NetError> {
        let reply = self
            .join(
                &format!("game:{session}"),
                json!({
                    "game": "idaptik", "role": role.as_str(), "protocol": LEGACY_PROTOCOL,
                    "encoding": "json", "binary_format": "none",
                }),
            )
            .await?;
        check_legacy_receipt(&reply, role)
    }

    pub(crate) async fn claim(
        &mut self,
        invite: &burble_client::private_game::Invite,
        token: Option<&str>,
    ) -> Result<burble_client::private_game::Claim, NetError> {
        let Channel::Text { inner, scope } = &mut self.channel else {
            return Err(NetError::Session("session already joined".into()));
        };
        let claim = invite.claim(inner, token).await?;
        *scope = Some((invite.session_id.clone(), invite.epoch.clone()));
        Ok(claim)
    }

    pub(crate) fn is_scoped(&self) -> bool {
        !matches!(self.channel, Channel::Text { scope: None, .. })
    }

    pub async fn push(&mut self, event: &str, payload: Value) -> Result<Value, NetError> {
        match &mut self.channel {
            Channel::Text { inner, scope } => {
                let reply = inner.push(event, payload).await?;
                if let Some((session, epoch)) = scope
                    && !(reply["evidence"] == "accepted"
                        && reply["issuer"] == "burble-admission"
                        && reply["protocol"] == "admission-v1"
                        && reply["relayed"] == true
                        && reply["session_id"] == *session
                        && reply["epoch"] == *epoch)
                {
                    return Err(NetError::Session(
                        "relay did not accept this message in the claimed epoch".into(),
                    ));
                }
                Ok(reply)
            }
            Channel::Journal { session, .. } => {
                let seq = session.writer_seq + 1;
                // Retry the same bytes and writer sequence after an uncertain ACK.
                let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
                let mut retried_ack = false;
                let receipt = loop {
                    match session.publish(seq, event, &payload).await {
                        Err(burble_client::Error::Timeout(_)) if !retried_ack => {
                            retried_ack = true;
                        }
                        Err(burble_client::Error::Rejected { response, .. })
                            if response["reason"] == "backpressure"
                                && tokio::time::Instant::now() < deadline =>
                        {
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                        result => break result?,
                    }
                };
                Ok(json!({"evidence":"durable", "offset":receipt.offset}))
            }
        }
    }

    pub(crate) async fn send_command(&mut self, seq: u64, payload: Value) -> Result<(), NetError> {
        let reply = self.push("command", payload).await?;
        let confirmed = match self.channel {
            Channel::Journal { .. } => reply["evidence"] == "durable",
            Channel::Text { .. } => reply["relayed"] == true,
        };
        if !confirmed {
            return Err(NetError::Session(format!(
                "relay refused command seq {seq}"
            )));
        }
        Ok(())
    }

    pub async fn next_broadcast(&mut self, wait: Duration) -> Result<Option<Broadcast>, NetError> {
        match &mut self.channel {
            Channel::Text { inner, .. } => Ok(inner.next_broadcast(wait).await?),
            Channel::Journal {
                session,
                last_record,
            } => {
                let deadline = tokio::time::Instant::now() + wait;
                loop {
                    if let Some(record) = session.replay(session.delivered_cursor).await? {
                        check_journal_sender(&record.message, &record.sender)?;
                        session.delivered(record.position).await?;
                        *last_record = Some(record.position);
                        return Ok(Some(record.message));
                    }
                    let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                    if remaining.is_zero() {
                        return Ok(None);
                    }
                    tokio::time::sleep(remaining.min(Duration::from_millis(10))).await;
                }
            }
        }
    }

    pub(crate) fn next_writer_sequence(&self) -> Option<u64> {
        match &self.channel {
            Channel::Journal { session, .. } => session.writer_seq.checked_add(1),
            Channel::Text { .. } => None,
        }
    }

    pub(crate) fn last_position(&self) -> Option<burble_client::session::Position> {
        match self.channel {
            Channel::Journal { last_record, .. } => last_record,
            Channel::Text { .. } => None,
        }
    }

    pub(crate) async fn applied(
        &mut self,
        pos: Option<burble_client::session::Position>,
    ) -> Result<(), NetError> {
        if let (Channel::Journal { session, .. }, Some(pos)) = (&mut self.channel, pos) {
            session.applied(pos).await?;
        }
        Ok(())
    }

    pub async fn leave(&mut self) {
        match &mut self.channel {
            Channel::Text { inner, .. } => inner.leave().await,
            Channel::Journal { session, .. } => session.leave().await,
        }
    }
}

fn check_journal_sender(message: &Broadcast, sender: &str) -> Result<(), NetError> {
    match message.event.as_str() {
        "command" => {
            let (_, command) = decode_command(&message.payload)?;
            let authorized = matches!(
                (seat_for(&command), sender),
                (Seat::Infiltrator | Seat::Either, "infiltrator")
                    | (Seat::Hacker | Seat::Either, "hacker")
            );
            if !authorized {
                return Err(NetError::Protocol(
                    "game command conflicts with authenticated sender".into(),
                ));
            }
        }
        "event"
            if message
                .payload
                .get("role")
                .is_some_and(|role| role != sender) =>
        {
            return Err(NetError::Protocol(
                "game event conflicts with authenticated sender".into(),
            ));
        }
        _ => {}
    }
    Ok(())
}

fn check_legacy_receipt(reply: &Value, role: Role) -> Result<(), NetError> {
    if reply["protocol"] == LEGACY_PROTOCOL
        && reply["game"] == "idaptik"
        && reply["role"] == role.as_str()
    {
        Ok(())
    } else {
        Err(NetError::Protocol(
            "relay did not confirm the requested local game, role and protocol".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::encode_command;
    use idaptik_core::Command;

    #[test]
    fn journal_commands_follow_authenticated_seat_policy() {
        for (command, infiltrator_allowed, hacker_allowed) in [
            (Command::Jump, true, false),
            (Command::Unpivot, false, true),
            (Command::Restart, true, true),
        ] {
            let message = Broadcast {
                event: "command".into(),
                payload: encode_command(&command, 1, 1).unwrap(),
            };
            assert_eq!(
                check_journal_sender(&message, "infiltrator").is_ok(),
                infiltrator_allowed
            );
            assert_eq!(
                check_journal_sender(&message, "hacker").is_ok(),
                hacker_allowed
            );
            assert!(check_journal_sender(&message, "unrecognized").is_err());
        }
    }

    #[test]
    fn legacy_join_requires_positive_confirmation_of_all_three_fields() {
        let role = Role::Hacker;
        let receipt = json!({"game":"idaptik", "role":"hacker", "protocol":LEGACY_PROTOCOL});
        assert!(check_legacy_receipt(&receipt, role).is_ok());
        for (field, wrong) in [
            ("protocol", "admission-v1"),
            ("game", "other"),
            ("role", "infiltrator"),
        ] {
            let mut missing = receipt.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(check_legacy_receipt(&missing, role).is_err());
            missing[field] = json!(wrong);
            assert!(check_legacy_receipt(&missing, role).is_err());
        }
    }
}
