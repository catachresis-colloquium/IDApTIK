//! Enrol a device once and fetch the current certificate-bound assignment on each play.
use crate::envelope::Role;
use crate::error::NetError;
use crate::host::{Credentials, play_invite};
use crate::live::{LiveConfig, LiveEnd, LiveFrontend};
use burble_client::private_game::{self, Assignment};
use idaptik_tui::{headless, script::ScriptFile};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    endpoint: String,
    role: Role,
    ca: PathBuf,
    certificate: PathBuf,
    key: PathBuf,
}

impl Profile {
    // Keep the same handle locked until this seat is released. File locking
    // and the bounded read run together on the blocking I/O pool.
    fn read_locked(path: &Path) -> Result<(File, Self), NetError> {
        use std::io::Read;
        let mut file = File::open(path).map_err(local)?;
        file.try_lock().map_err(|_| {
            NetError::Session("this paired profile is already in use or cannot be locked".into())
        })?;
        let mut bytes = Vec::new();
        (&mut file)
            .take(16_385)
            .read_to_end(&mut bytes)
            .map_err(local)?;
        if bytes.len() > 16_384 {
            return Err(NetError::Session("oversized paired profile".into()));
        }
        let profile: Profile = serde_json::from_slice(&bytes)
            .map_err(|_| NetError::Session("invalid paired profile".into()))?;
        Ok((file, profile))
    }
}

fn local(e: std::io::Error) -> NetError {
    NetError::Session(format!("paired profile: {e}"))
}

/// Record paths on the device that owns the key. Keep tickets out of the profile.
pub fn pair(
    path: &Path,
    endpoint: String,
    role: Role,
    ca: &Path,
    cert: &Path,
    key: &Path,
) -> Result<(), NetError> {
    private_game::validate_pairing_endpoint(&endpoint)?;
    let profile = Profile {
        endpoint,
        role,
        ca: ca.canonicalize().map_err(local)?,
        certificate: cert.canonicalize().map_err(local)?,
        key: key.canonicalize().map_err(local)?,
    };
    let bytes =
        serde_json::to_vec_pretty(&profile).map_err(|e| NetError::Protocol(e.to_string()))?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(local)?;
    tmp.write_all(&bytes).map_err(local)?;
    tmp.as_file().sync_all().map_err(local)?;
    tmp.persist_noclobber(path).map_err(|e| local(e.error))?;
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Mission {
    seed: Option<u32>,
    difficulty: Option<String>,
    scenario: Option<String>,
    supervised: bool,
    reduced_motion: bool,
    max_ticks: Option<u64>,
}

impl Mission {
    fn script(self, epoch: &str) -> Result<ScriptFile, NetError> {
        // Stable and non-secret. Both players derive the same new seed for this epoch.
        let seed = self.seed.unwrap_or_else(|| {
            epoch.bytes().fold(2166136261u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(16777619)
            })
        });
        let max_ticks = self.max_ticks.unwrap_or(90_000);
        if max_ticks == 0 {
            return Err(NetError::Protocol(
                "mission tick budget must be positive".into(),
            ));
        }
        let script = ScriptFile {
            seed,
            max_ticks,
            reduced_motion: self.reduced_motion,
            supervised: self.supervised,
            difficulty: self.difficulty.unwrap_or_else(|| "standard".into()),
            scenario: self.scenario,
            commands: vec![],
            expected_event_log: None,
        };
        headless::build(&script).map_err(NetError::Session)?;
        Ok(script)
    }
}

pub struct PairedRun {
    // OS locks are released if either the game or the machine stops.
    _profile: File,
    path: PathBuf,
    identity: Credentials,
    assignment: Assignment,
    script: ScriptFile,
    pub role: Role,
}

impl PairedRun {
    pub fn mission(&self) -> &ScriptFile {
        &self.script
    }
    pub async fn open(path: &Path, selected: Option<&str>) -> Result<Self, NetError> {
        let owned_path = path.to_owned();
        let (file, profile) =
            tokio::task::spawn_blocking(move || Profile::read_locked(&owned_path))
                .await
                .map_err(|e| NetError::Session(format!("opening paired profile: {e}")))??;
        let identity = Credentials::read(&profile.ca, &profile.certificate, &profile.key).await?;
        let assignment = tokio::time::timeout(
            Duration::from_secs(15),
            private_game::pickup(
                &profile.endpoint,
                "idaptik",
                profile.role.as_str(),
                selected,
                &identity.ca,
                &identity.certificate,
                &identity.key,
            ),
        )
        .await
        .map_err(|_| NetError::Timeout("paired host assignment"))??;
        let mission: Mission = serde_json::from_value(assignment.settings.clone())
            .map_err(|_| NetError::Protocol("host supplied unsupported mission settings".into()))?;
        let script = mission.script(&assignment.invite.epoch)?;
        Ok(Self {
            _profile: file,
            path: path.to_owned(),
            identity,
            assignment,
            script,
            role: profile.role,
        })
    }
    pub fn rejoining(&self) -> bool {
        self.assignment.claimed
    }

    pub async fn play<F: LiveFrontend>(self, frontend: &mut F) -> Result<LiveEnd, NetError> {
        let invite = self.assignment.invite;
        let cfg = LiveConfig {
            session_id: invite.session_id.clone(),
            role: self.role,
            join_timeout: Duration::from_secs(900),
            grace: Duration::from_secs(7),
            rejoin_window: Duration::from_secs(240),
            tick: Duration::from_secs_f64(1.0 / 60.0),
            input_delay: 3,
            die_at_step: None,
            rejoin: self.assignment.claimed,
        };
        let endpoint = invite.endpoint.clone();
        play_invite(
            &endpoint,
            invite,
            &self.identity,
            &self.path,
            &cfg,
            &self.script,
            frontend,
        )
        .await
    }
}
