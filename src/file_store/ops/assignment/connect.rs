//! Reading connections, and releasing the runs of those that went quiet.

use super::*;

/// The ID of an agent's active connection, read under a project lock the caller holds.
pub(in crate::file_store::ops) fn active_connection_locked(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    agent_id: &str,
) -> Result<Option<String>, CliError> {
    let connections: ConnectionsFile = load(shared, &connections_path(project_dir))?;
    Ok(connections
        .connections
        .iter()
        .find(|c| is_agent_connection(c, agent_id))
        .map(|c| c.id.clone()))
}

/// [`active_connection_locked`] for a resume: a connection that has shown no activity for
/// [`STALE_RUN_SECONDS`] does not count, because the next stale-run sweep would pause the run again.
pub(in crate::file_store::ops) fn fresh_connection_locked(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    agent_id: &str,
    now: DateTime<Utc>,
) -> Result<Option<String>, CliError> {
    let connections: ConnectionsFile = load(shared, &connections_path(project_dir))?;
    let limit = Duration::seconds(STALE_RUN_SECONDS);
    Ok(connections
        .connections
        .iter()
        .find(|c| is_agent_connection(c, agent_id) && now - c.last_activity_at <= limit)
        .map(|c| c.id.clone()))
}

impl FileStore {
    /// Check a secret and, at most every half minute, record the activity. Used by commands that
    /// only need to know which connection they are.
    pub fn verify_connection(
        &self,
        project: &ProjectId,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<Verified, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        verify_locked(shared, &dir, secret, stamp(now))
    }

    /// The active connection of an agent, if it has one.
    pub fn active_connection_of(
        &self,
        project: &ProjectId,
        agent_id: &str,
    ) -> Result<Option<String>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        active_connection_locked(shared, &dir, agent_id)
    }

    /// Put running tasks back to waiting when the connection that set them running is gone
    /// (revoked or replaced) or has shown no activity for [`STALE_RUN_SECONDS`].
    pub fn release_stale_runs(
        &self,
        project: &ProjectId,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let limit = Duration::seconds(STALE_RUN_SECONDS);
        self.pause_runs_locked(
            project,
            &dir,
            |task| {
                let Some(id) = task.run_connection_id.as_deref() else {
                    return false;
                };
                match connections.connections.iter().find(|c| c.id == id) {
                    // An orchestrator holds no run, so it never releases one.
                    Some(c) if c.role == ConnectionRole::Orchestrator => false,
                    Some(c) => !is_active(c) || now - c.last_activity_at > limit,
                    None => true,
                }
            },
            "The session shows no activity; the task is waiting.",
            now,
        )
    }
}
