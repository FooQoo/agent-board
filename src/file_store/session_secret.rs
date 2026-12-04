//! Where a session's connection secret is found, and where an orchestrator chat keeps its own.
//!
//! A session the board starts gets its secret in `AGBOARD_CONNECTION_SECRET`. The secret is never
//! printed and never written to a shared file. An approved orchestrator chat keeps its secret in
//! a private file under the data area, named after its process.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::FileStore;
use super::ops::AgentScope;
use crate::domain::ProjectId;

/// The environment variable that carries the secret of a session the board launched.
pub(crate) const SECRET_ENV: &str = crate::env_name!("CONNECTION_SECRET");

/// Where the secrets of orchestrator chats are kept, under the data area.
pub(crate) const SECRETS_DIR: &str = "orchestrator-secrets";

/// The secret of this process's session, if the board gave it one.
pub fn load_secret() -> Option<String> {
    std::env::var(SECRET_ENV)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// The agent the calling session is connected as. `None` when this process holds no active
/// connection: it is then shown the whole board, and the write guard still decides what it may
/// change.
pub(crate) fn session_scope(shared: &Path, project: &ProjectId) -> Option<AgentScope> {
    let secret = load_secret()?;
    FileStore::open(shared)
        .agent_scope(project, &secret, chrono::Utc::now())
        .ok()
}

/// The part of an orchestrator secret's file name that stands for the chat's process
/// fingerprint: the first 16 hexadecimal digits of its SHA-256.
pub(crate) fn fingerprint_tag(fingerprint: &str) -> String {
    let hex: String = Sha256::digest(fingerprint.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    hex[..16].to_string()
}

/// The file that keeps the secret of the orchestrator chat with this process id and fingerprint.
pub(crate) fn orchestrator_secret_path(data_dir: &Path, pid: u32, fingerprint: &str) -> PathBuf {
    data_dir
        .join(SECRETS_DIR)
        .join(format!("{pid}-{}", fingerprint_tag(fingerprint)))
}

/// Forget the secret of the chat with this process id and fingerprint, as the board does when
/// it ends the chat's connection.
pub(crate) fn remove_orchestrator_secret(data_dir: &Path, pid: u32, fingerprint: &str) {
    let _ = std::fs::remove_file(orchestrator_secret_path(data_dir, pid, fingerprint));
}
