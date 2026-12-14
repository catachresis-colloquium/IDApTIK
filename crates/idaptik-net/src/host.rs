//! Explicit remote admission and the legacy loopback entry point used by both live frontends.
use crate::{
    envelope::Role,
    error::NetError,
    live::{LiveConfig, LiveEnd, LiveFrontend, run_joined_live_seat, run_live_seat},
    phoenix::PhoenixClient,
    transport::SessionTransport,
    ws::PlainWebSocketTransport,
};
use burble_client::{TextTransport, WebSocketTransport, private_game::Invite};
use idaptik_tui::script::ScriptFile;
use std::{
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(clap::Args, Debug, Default, Clone)]
pub struct PrivateOptions {
    /// Certificate-bound invitation from the private host.
    #[arg(long, requires_all = ["tls_ca", "tls_cert", "tls_key"])]
    pub invite: Option<PathBuf>,
    /// Independently trusted host CA in PEM format.
    #[arg(long, requires = "invite")]
    pub tls_ca: Option<PathBuf>,
    /// Participant certificate chain in PEM format.
    #[arg(long, requires = "invite")]
    pub tls_cert: Option<PathBuf>,
    /// Participant's private key in PEM format.
    #[arg(long, requires = "invite")]
    pub tls_key: Option<PathBuf>,
}

pub(crate) struct Credentials {
    pub ca: Vec<u8>,
    pub certificate: Vec<u8>,
    pub key: Vec<u8>,
}

impl Credentials {
    pub async fn read(ca: &Path, certificate: &Path, key: &Path) -> Result<Self, NetError> {
        let (ca, certificate, key) = tokio::try_join!(
            tokio::fs::read(ca),
            tokio::fs::read(certificate),
            tokio::fs::read(key)
        )
        .map_err(file_error)?;
        Ok(Self {
            ca,
            certificate,
            key,
        })
    }
}

impl SessionTransport for WebSocketTransport {
    async fn send_text(&mut self, text: String) -> Result<(), NetError> {
        Ok(TextTransport::send_text(self, text).await?)
    }
    async fn recv_text(&mut self) -> Result<Option<String>, NetError> {
        Ok(TextTransport::recv_text(self).await?)
    }
    async fn close(&mut self) -> Result<(), NetError> {
        Ok(TextTransport::close(self).await?)
    }
}

fn file_error(e: std::io::Error) -> NetError {
    NetError::Session(format!("private seat file: {e}"))
}
fn required(path: &Option<PathBuf>) -> Result<&Path, NetError> {
    path.as_deref()
        .ok_or_else(|| NetError::Session("missing TLS configuration".into()))
}

fn save_token(path: &Path, value: &str, rejoining: bool) -> Result<(), NetError> {
    // NamedTempFile creates a private file. Use the same directory so replacing
    // a rotating credential never leaves a partial token on disk.
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(file_error)?;
    file.write_all(value.as_bytes()).map_err(file_error)?;
    file.as_file().sync_all().map_err(file_error)?;
    if rejoining {
        file.persist(path)
    } else {
        file.persist_noclobber(path)
    }
    .map_err(|e| file_error(e.error))?;
    Ok(())
}

pub async fn play<F: LiveFrontend>(
    endpoint: &str,
    options: &PrivateOptions,
    cfg: &LiveConfig,
    script: &ScriptFile,
    frontend: &mut F,
) -> Result<LiveEnd, NetError> {
    let Some(path) = &options.invite else {
        // The launcher supplies a bare local endpoint. The pinned relay requires
        // explicit guest identity even for the two local test seats.
        let mut url = endpoint.to_owned();
        let has_identity = endpoint.split_once('?').is_some_and(|(_, q)| {
            q.split('&')
                .any(|f| f.starts_with("guest=") || f.starts_with("token="))
        });
        if !has_identity {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str("guest=true&display_name=");
            url.push_str(cfg.role.as_str());
        }
        let socket = PlainWebSocketTransport::connect(&url).await?;
        return run_live_seat(&mut PhoenixClient::new(socket), cfg, script, frontend).await;
    };
    let invite: Invite = serde_json::from_slice(&tokio::fs::read(path).await.map_err(file_error)?)
        .map_err(|_| NetError::Session("invalid private seat invitation".into()))?;
    let credentials = Credentials::read(
        required(&options.tls_ca)?,
        required(&options.tls_cert)?,
        required(&options.tls_key)?,
    )
    .await?;
    play_invite(endpoint, invite, &credentials, path, cfg, script, frontend).await
}

pub(crate) async fn play_invite<F: LiveFrontend>(
    endpoint: &str,
    invite: Invite,
    credentials: &Credentials,
    path: &Path,
    cfg: &LiveConfig,
    script: &ScriptFile,
    frontend: &mut F,
) -> Result<LiveEnd, NetError> {
    if invite.game != "idaptik"
        || invite.session_id != cfg.session_id
        || invite.role.parse::<Role>() != Ok(cfg.role)
    {
        return Err(NetError::Session(
            "invitation does not match the configured game, session and seat".into(),
        ));
    }
    let mut token_file = path.as_os_str().to_owned();
    // Burble issues a random URL-safe epoch. Validate it before making it
    // part of a filename. New invitations can replace the same familiar path.
    if invite.epoch.is_empty()
        || invite.epoch.len() > 64
        || !invite
            .epoch
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(NetError::Session("invalid private session epoch".into()));
    }
    token_file.push(format!(".{}.rejoin", invite.epoch));
    let token_file = PathBuf::from(token_file);
    let previous = if cfg.rejoin {
        Some(
            tokio::fs::read_to_string(&token_file)
                .await
                .map_err(file_error)?,
        )
    } else {
        if tokio::fs::try_exists(&token_file)
            .await
            .map_err(file_error)?
        {
            return Err(NetError::Session(
                "this invite has a rejoin credential; use --rejoin or a new invite".into(),
            ));
        }
        None
    };
    // Read the existing receipt before rotating a returning credential. For a
    // fresh claim, persist P before making the first rejoin credential visible.
    let mut receipt = if frontend.ready_lobby() && cfg.rejoin {
        crate::ready::PhaseReceipt::open(&token_file, true).await?
    } else {
        None
    };
    // Recovered-journal admission (#211): a roster revision above 1
    // means the host recovered its transport journal. That is safe to
    // re-enter only when this seat can prove it never released a
    // gameplay watermark (phase receipt still pending, `P`): journal
    // replay plus the tick-zero lobby then reconstructs the session.
    // A released watermark (`R`), a missing receipt, or a fresh claim
    // against a recovered journal has no application recovery point,
    // so it still fails closed -- with the reason named.
    if invite.protocol == burble_client::session::PROTOCOL {
        recovered_journal_admission(
            invite.roster_revision,
            cfg.rejoin,
            receipt.as_ref().map(|r| r.pending),
        )?;
    }
    let (mut client, claim) = tokio::time::timeout(Duration::from_secs(15), async {
        let socket = invite
            .connect(
                endpoint,
                &credentials.ca,
                &credentials.certificate,
                &credentials.key,
            )
            .await?;
        let pair = if invite.protocol == burble_client::session::PROTOCOL {
            let (session, claim) = burble_client::session::Session::join(
                burble_client::PhoenixClient::new(socket),
                &invite,
                previous.as_deref(),
            )
            .await?;
            (PhoenixClient::from_journal(session), claim)
        } else {
            let mut client = PhoenixClient::new(socket);
            let claim = client.claim(&invite, previous.as_deref()).await?;
            (client, claim)
        };
        Ok::<_, NetError>(pair)
    })
    .await
    .map_err(|_| NetError::Timeout("private TLS admission"))??;
    let rejoining = cfg.rejoin;
    if frontend.ready_lobby() && !rejoining {
        receipt = crate::ready::PhaseReceipt::open(&token_file, false).await?;
    }
    tokio::task::spawn_blocking(move || save_token(&token_file, &claim.rejoin_token, rejoining))
        .await
        .map_err(|e| NetError::Session(format!("saving rejoin credential: {e}")))??;
    let end = run_joined_live_seat(
        &mut client,
        cfg,
        script,
        frontend,
        claim.last_seq.unwrap_or(0),
        receipt,
    )
    .await?;
    confirm_private_end(end, rejoining)
}

/// Decide whether a (possibly recovered) journal session may be
/// entered. `receipt_pending` is the phase receipt state: `Some(true)`
/// never released a watermark, `Some(false)` released one, `None` no
/// receipt evidence. See the call site for the reasoning (#211).
fn recovered_journal_admission(
    roster_revision: Option<u64>,
    rejoining: bool,
    receipt_pending: Option<bool>,
) -> Result<(), NetError> {
    if roster_revision.is_none_or(|revision| revision <= 1) {
        return Ok(());
    }
    match (rejoining, receipt_pending) {
        (true, Some(true)) => Ok(()),
        (true, Some(false)) => Err(NetError::Session(
            "recovered transport journal: this seat already released a gameplay watermark and has no application recovery point; start a fresh private game".into(),
        )),
        (true, None) => Err(NetError::Session(
            "recovered transport journal: no phase receipt proves this seat never released a watermark; start a fresh private game".into(),
        )),
        (false, _) => Err(NetError::Session(
            "recovered transport journal requires a rejoining seat with a pending phase receipt; start a fresh private game".into(),
        )),
    }
}

fn confirm_private_end(end: LiveEnd, rejoining: bool) -> Result<LiveEnd, NetError> {
    match &end {
        LiveEnd::Completed(run) => match run.peer_digest_match {
            Some(true) => Ok(end),
            Some(false) => Err(NetError::Session(
                "private peers finished with different event logs".into(),
            )),
            None => Err(NetError::Session(
                "private peer did not confirm the final event log".into(),
            )),
        },
        LiveEnd::NoPeer => Err(NetError::Timeout(if rejoining {
            "private peer resync"
        } else {
            "private peer hello"
        })),
        LiveEnd::PeerGone { step } => Err(NetError::Session(format!(
            "private peer did not rejoin after step {step}"
        ))),
        LiveEnd::Quit { .. } | LiveEnd::DiedOnPurpose => Ok(end),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{live::LiveArtifacts, lockstep::LockstepCore};

    fn completed(peer_digest_match: Option<bool>) -> LiveEnd {
        let script: ScriptFile = serde_json::from_str(include_str!(
            "../../../fixtures/session_relay/live_script.json"
        ))
        .unwrap();
        let (event_log, debrief, final_snapshot) = LockstepCore::new(Role::Hacker, 3, &script)
            .unwrap()
            .into_artifacts();
        LiveEnd::Completed(Box::new(LiveArtifacts {
            event_log,
            debrief,
            final_snapshot,
            peer_digest_match,
        }))
    }

    #[test]
    fn private_completion_requires_matching_event_logs() {
        assert!(matches!(
            confirm_private_end(completed(Some(true)), false),
            Ok(LiveEnd::Completed(_))
        ));
        assert!(matches!(
            confirm_private_end(completed(Some(false)), false),
            Err(NetError::Session(_))
        ));
        assert!(matches!(
            confirm_private_end(completed(None), true),
            Err(NetError::Session(_))
        ));
    }

    #[test]
    fn recovered_journal_admission_matrix() {
        // Fresh journal: always admitted.
        assert!(recovered_journal_admission(None, false, None).is_ok());
        assert!(recovered_journal_admission(Some(1), false, None).is_ok());
        // Recovered journal, rejoining, never released a watermark.
        assert!(recovered_journal_admission(Some(2), true, Some(true)).is_ok());
        // Recovered journal without that proof: refused, reason named.
        for (rejoining, pending) in [
            (true, Some(false)),
            (true, None),
            (false, Some(true)),
            (false, None),
        ] {
            let err = recovered_journal_admission(Some(2), rejoining, pending)
                .expect_err("must fail closed");
            assert!(
                format!("{err}").contains("recovered transport journal"),
                "{err}"
            );
        }
    }

    #[test]
    fn private_timeouts_distinguish_join_from_resync_and_peer_loss() {
        assert!(matches!(
            confirm_private_end(LiveEnd::NoPeer, false),
            Err(NetError::Timeout("private peer hello"))
        ));
        assert!(matches!(
            confirm_private_end(LiveEnd::NoPeer, true),
            Err(NetError::Timeout("private peer resync"))
        ));
        assert!(
            matches!(confirm_private_end(LiveEnd::PeerGone { step: 12 }, false), Err(NetError::Session(reason)) if reason.contains("12"))
        );
        assert!(matches!(
            confirm_private_end(LiveEnd::Quit { step: 12 }, false),
            Ok(LiveEnd::Quit { step: 12 })
        ));
    }
}
