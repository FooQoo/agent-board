//! How a connection ends: replaced by a new one, released when the attempt it was opened for
//! ends, revoked by id, or, for an orchestrator, ended by the person or the sweep.

use super::*;

/// The one way a connection ends: every active record `which` picks is revoked at `now`, and
/// marked as replaced by `replaced_by` when a new connection takes its place. Returns the IDs
/// of the agent connections it revoked, the only ones a card can run on; the caller puts those
/// cards back to waiting (see `FileStore::revoke_locked`). An orchestrator holds no run, so
/// revoking one needs nothing more.
pub(super) fn revoke_where(
    connections: &mut ConnectionsFile,
    now: DateTime<Utc>,
    replaced_by: Option<&str>,
    which: impl Fn(&ConnectionRecord) -> bool,
) -> Vec<String> {
    let mut agents = Vec::new();
    for record in connections
        .connections
        .iter_mut()
        .filter(|c| is_active(c) && which(c))
    {
        record.revoked_at = Some(now);
        record.replaced_by = replaced_by.map(str::to_string);
        if record.role == ConnectionRole::Agent {
            agents.push(record.id.clone());
        }
    }
    agents
}

/// The records worth saving: the active ones. A revoked record authorizes nothing and nothing
/// reads it (a secret without a record is refused the same way, and a card whose connection is
/// gone is paused the same way), so it is dropped when the file is next saved instead of
/// piling up with every run.
pub(super) fn kept(connections: &ConnectionsFile) -> ConnectionsFile {
    ConnectionsFile {
        format_version: connections.format_version,
        connections: connections
            .connections
            .iter()
            .filter(|c| is_active(c))
            .cloned()
            .collect(),
    }
}

impl FileStore {
    /// Revoke the active connections `which` picks (see [`revoke_where`]) and put the cards
    /// running on them back to waiting, with `reason` in their history. Every agent connection
    /// ends here: replaced by a new one, released at the end of its run, or revoked by id. The
    /// caller holds the project lock and saves `connections` afterwards.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn revoke_locked(
        &self,
        project: &ProjectId,
        dir: &std::path::Path,
        connections: &mut ConnectionsFile,
        replaced_by: Option<&str>,
        which: impl Fn(&ConnectionRecord) -> bool,
        reason: (&str, &str),
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
        let revoked = revoke_where(connections, now, replaced_by, which);
        if revoked.is_empty() {
            return Ok(Vec::new());
        }
        self.pause_runs_locked(
            project,
            dir,
            |task| {
                task.run_connection_id
                    .as_deref()
                    .is_some_and(|id| revoked.iter().any(|r| r == id))
            },
            reason,
            now,
        )
    }

    /// Revoke the agent connection `connection_id`: its running tasks go back to waiting and
    /// its secret works no more. A connection that is already gone is not an error.
    pub fn revoke_board_connection(
        &self,
        project: &ProjectId,
        connection_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
        self.end_agent_connections(project, |c| c.id == connection_id, now)
    }

    /// The attempt the board opened a connection for has ended: the connection is revoked by
    /// the attempt saved on its record, and its running tasks go back to waiting. It works the
    /// same after a restart of the server, and an attempt without an open connection is not an
    /// error.
    pub fn release_run_connection(
        &self,
        project: &ProjectId,
        attempt: i64,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
        self.end_agent_connections(project, |c| c.attempt_id == Some(attempt), now)
    }

    /// A board run ended for good (see `runtime::run_end`): the connections opened for its
    /// `attempts` are revoked, with no card put back to waiting, because how the run ended
    /// already says how its card stands. Card `task` lets go of the connection it ran on when
    /// that was one of them, or whatever it was when `finished`: a card that is done or archived
    /// has no run on it any more. A card that is gone, and a connection that is gone, are not
    /// errors.
    pub fn end_run_connections(
        &self,
        project: &ProjectId,
        attempts: &[i64],
        task: Option<i64>,
        finished: bool,
        now: DateTime<Utc>,
    ) -> Result<(), CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let revoked = revoke_where(&mut connections, now, None, |c| {
            c.role == ConnectionRole::Agent
                && c.attempt_id
                    .is_some_and(|attempt| attempts.contains(&attempt))
        });
        if !revoked.is_empty() {
            save_connections(shared, &dir, &connections)?;
        }
        let Some(task) = task else {
            return Ok(());
        };
        let Ok(mut card) = reader::read_task_strict(shared, project, task) else {
            return Ok(());
        };
        let held = card
            .run_connection_id
            .as_deref()
            .is_some_and(|id| finished || revoked.iter().any(|r| r == id));
        if held {
            let _exempt = exempt();
            card.run_connection_id = None;
            save_task(shared, &dir, &card)?;
        }
        Ok(())
    }

    fn end_agent_connections(
        &self,
        project: &ProjectId,
        which: impl Fn(&ConnectionRecord) -> bool,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let which = |c: &ConnectionRecord| c.role == ConnectionRole::Agent && which(c);
        if !connections
            .connections
            .iter()
            .any(|c| is_active(c) && which(c))
        {
            return Ok(Vec::new());
        }
        let paused = self.revoke_locked(
            project,
            &dir,
            &mut connections,
            None,
            which,
            (
                "The board's session ended; the task is waiting.",
                "ボードのセッションが終わったため、タスクを待機にしました。",
            ),
            now,
        )?;
        save_connections(shared, &dir, &connections)?;
        Ok(paused)
    }
}
