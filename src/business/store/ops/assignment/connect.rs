//! Reading connections, and releasing the runs of those that went quiet.

use super::*;

/// The connection a paused card of `agent_id` resumes on: the connection of the card's own
/// board run, or else the agent's session connection. The run of another card never takes it,
/// because that session works on its own card only. A connection that has shown no activity
/// for [`STALE_RUN_SECONDS`] does not count, because the next stale-run sweep would pause the
/// run again.
pub(in crate::business) fn fresh_connection_locked(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    agent_id: &str,
    task_id: i64,
    now: DateTime<Utc>,
) -> Result<Option<String>, CliError> {
    let connections: ConnectionsFile = load(shared, &connections_path(project_dir))?;
    let limit = Duration::seconds(STALE_RUN_SECONDS);
    let fresh = |c: &&ConnectionRecord| {
        is_agent_connection(c, agent_id) && now - c.last_activity_at <= limit
    };
    let own_run = connections
        .connections
        .iter()
        .filter(fresh)
        .rfind(|c| c.run == Some(RunScope::Card { task_id }));
    let session = || {
        connections
            .connections
            .iter()
            .filter(fresh)
            .find(|c| c.run.is_none())
    };
    Ok(own_run.or_else(session).map(|c| c.id.clone()))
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
            (
                "The session shows no activity; the task is waiting.",
                "セッションに動きがないため、タスクを待機にしました。",
            ),
            now,
        )
    }
}

impl FileStore {
    /// Whether a person's own session of `agent_id` (its connection outside the board's runs)
    /// showed activity since `since`: a question asked then may be that session's. The board's
    /// own runs have connections of their own and never count. A connection records its activity
    /// at most every half minute, so callers allow for that in `since`.
    pub fn session_active_since(
        &self,
        project: &ProjectId,
        agent_id: &str,
        since: DateTime<Utc>,
    ) -> bool {
        let shared = self.shared_dir();
        let Ok((dir, _lock)) = lock_project(shared, project) else {
            return false;
        };
        let Ok(connections) = load::<ConnectionsFile>(shared, &connections_path(&dir)) else {
            return false;
        };
        let since = stamp(since);
        connections.connections.iter().any(|c| {
            is_agent_connection(c, agent_id) && c.run.is_none() && c.last_activity_at >= since
        })
    }
}
