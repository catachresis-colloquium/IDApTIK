//! IDApTIK's transport/error adapter around the canonical Burble Phoenix
//! Channels client.
//!
//! The game state machines keep depending on [`SessionTransport`] and
//! [`NetError`], while Phoenix V2 framing, reply correlation, broadcast
//! buffering, topic filtering, and heartbeats are supplied by
//! `burble-client`. This keeps the game independent of the concrete socket
//! without maintaining a second protocol implementation.

use crate::envelope::Role;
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

/// A single-channel Phoenix client backed by Burble's embeddable client.
pub struct PhoenixClient<T: SessionTransport> {
    inner: burble_client::PhoenixClient<TransportAdapter<T>>,
    scope: Option<(String, String)>,
}

impl<T: SessionTransport> PhoenixClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            inner: burble_client::PhoenixClient::new(TransportAdapter(transport)),
            scope: None,
        }
    }

    pub async fn join(&mut self, topic: &str, params: Value) -> Result<Value, NetError> {
        Ok(self.inner.join(topic, params).await?)
    }

    /// Enter the experimental local lane. Verify the relay's receipt before
    /// a client can send its game-level hello or announce a joined seat.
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
        let claim = invite.claim(&mut self.inner, token).await?;
        self.scope = Some((invite.session_id.clone(), invite.epoch.clone()));
        Ok(claim)
    }

    pub(crate) fn is_scoped(&self) -> bool {
        self.scope.is_some()
    }

    pub async fn push(&mut self, event: &str, payload: Value) -> Result<Value, NetError> {
        let reply = self.inner.push(event, payload).await?;
        if let Some((session, epoch)) = &self.scope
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

    pub async fn next_broadcast(&mut self, wait: Duration) -> Result<Option<Broadcast>, NetError> {
        Ok(self.inner.next_broadcast(wait).await?)
    }

    pub async fn leave(&mut self) {
        self.inner.leave().await;
    }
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
