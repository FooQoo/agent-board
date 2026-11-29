//! The agent the calling session is connected as, read once per command.

use std::path::Path;

use crate::domain::ProjectId;
use crate::file_store::{AgentScope, FileStore};

/// The agent the calling session is connected as. `None` when this process holds no active
/// connection: it is then shown the whole board, and the write guard still decides what it may
/// change.
pub(crate) fn session_scope(shared: &Path, project: &ProjectId) -> Option<AgentScope> {
    let secret = super::connection_store::load_secret()?;
    FileStore::open(shared)
        .agent_scope(project, &secret, chrono::Utc::now())
        .ok()
}
