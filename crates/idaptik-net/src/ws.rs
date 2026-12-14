//! `PlainWebSocketTransport` — `tokio-tungstenite` over TCP.
//!
//! Per ADR-0006 §2 this is "the test transport and the fallback transport,
//! forever". Under `wasm32`/Route A the same trait gets a browser-`WebSocket`
//! implementation instead; that lands with the gossamer wrap slice.

use crate::error::NetError;
use crate::transport::SessionTransport;
use futures_util::{SinkExt, StreamExt};
use std::net::IpAddr;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::http::Uri;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

/// A plain WebSocket pipe (ws:// or wss://).
pub struct PlainWebSocketTransport {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl PlainWebSocketTransport {
    /// Connect to a WebSocket URL (e.g. `ws://127.0.0.1:4000/voice/websocket`).
    /// The Phoenix `vsn=2.0.0` query parameter is appended if absent, so callers
    /// pass the endpoint and the protocol layer stays in one place.
    pub async fn connect(url: &str) -> Result<Self, NetError> {
        validate_local_endpoint(url)?;
        let url = if url.contains("vsn=") {
            url.to_owned()
        } else if url.contains('?') {
            format!("{url}&vsn=2.0.0")
        } else {
            format!("{url}?vsn=2.0.0")
        };
        let (stream, _response) = connect_async(&url)
            .await
            .map_err(|e| NetError::Transport(format!("local relay connection failed: {e}")))?;
        Ok(Self { stream })
    }
}

impl SessionTransport for PlainWebSocketTransport {
    async fn send_text(&mut self, text: String) -> Result<(), NetError> {
        self.stream
            .send(Message::text(text))
            .await
            .map_err(|e| NetError::Transport(format!("send: {e}")))
    }

    async fn recv_text(&mut self) -> Result<Option<String>, NetError> {
        // Pings are answered by tungstenite when the stream is polled; pongs
        // and other control frames are simply not ours to surface.
        while let Some(frame) = self.stream.next().await {
            match frame.map_err(|e| NetError::Transport(format!("recv: {e}")))? {
                Message::Text(t) => return Ok(Some(t.to_string())),
                Message::Binary(_) => {
                    return Err(NetError::Protocol(
                        "unexpected binary frame on the Phoenix socket".into(),
                    ));
                }
                Message::Close(_) => return Ok(None),
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => continue,
            }
        }
        Ok(None)
    }

    async fn close(&mut self) -> Result<(), NetError> {
        // Best-effort: a peer that already vanished is a closed pipe, not an error.
        let _ = self.stream.close(None).await;
        Ok(())
    }
}

/// Use the same URI parser as the socket library. A numeric loopback
/// literal needs no DNS lookup between validation and connection.
fn validate_local_endpoint(url: &str) -> Result<(), NetError> {
    let refused = || {
        NetError::Transport(
            "legacy game sessions require a numeric loopback WebSocket endpoint".into(),
        )
    };
    let uri: Uri = url.parse().map_err(|_| refused())?;
    let authority = uri.authority().ok_or_else(refused)?;
    let host = authority.host();
    let ip = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    if matches!(uri.scheme_str(), Some("ws" | "wss"))
        && !authority.as_str().contains('@')
        && ip.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    {
        Ok(())
    } else {
        Err(refused())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_endpoints_are_numeric_loopback_only() {
        for url in [
            "ws://127.0.0.1:4002/voice/websocket?guest=true",
            "ws://[::1]:4002/voice/websocket",
        ] {
            assert!(validate_local_endpoint(url).is_ok());
        }
        for url in [
            "ws://192.0.2.1/socket",
            "ws://relay.example/socket",
            "ws://localhost/socket",
            "ws://user@127.0.0.1/socket",
            "http://127.0.0.1/socket",
            // Wildcard and lookalike authorities are not loopback seats:
            // the guest identity this transport carries must never be
            // offered to a LAN, tailnet or public endpoint (issue #211).
            "ws://0.0.0.0:4000/voice/websocket?guest=true",
            "ws://[::]:4000/voice/websocket?guest=true",
            "ws://127.0.0.1.example.test/voice/websocket?guest=true",
            "wss://192.0.2.1/voice/websocket?guest=true",
            "ws://100.64.0.1/voice/websocket?guest=true",
        ] {
            assert!(validate_local_endpoint(url).is_err(), "{url}");
        }
    }

    #[tokio::test]
    async fn legacy_connect_refuses_remote_guest_endpoint_before_dialling() {
        // Validation runs before any socket is opened, so this refusal
        // needs no listener and sends no guest identity anywhere.
        let refused =
            PlainWebSocketTransport::connect("ws://192.0.2.1:4000/voice/websocket?guest=true")
                .await;
        assert!(matches!(refused, Err(NetError::Transport(_))));
    }
}
