//! Connections the board itself opens for the sessions it launches, and the shared part of
//! creating any connection.

use super::*;

/// What a new connection is made for.
pub(super) struct NewConnection<'a> {
    pub(super) agent: &'a AgentRecord,
    pub(super) origin: ConnectionOrigin,
    pub(super) tool: &'a str,
    pub(super) session_label: &'a str,
    /// Replace the agent's active connection instead of refusing with `agent_busy`.
    pub(super) replace: bool,
}

impl FileStore {
    /// Add a new connection to `connections` under the project lock the caller holds, revoking
    /// the agent's earlier active ones when `replace` is set and putting their running tasks
    /// back to waiting. `store_secret` gets the new secret before anything is saved; the caller
    /// saves `connections` afterwards.
    pub(super) fn install_connection_locked(
        &self,
        project: &ProjectId,
        dir: &std::path::Path,
        connections: &mut ConnectionsFile,
        new: NewConnection<'_>,
        now: DateTime<Utc>,
        store_secret: impl FnOnce(&str) -> Result<(), AgpjError>,
    ) -> Result<(ConnectionRecord, String), AgpjError> {
        let agent = new.agent;
        let id = format!("C-{}", hex(&random_bytes::<6>()?));
        let secret = format!("{SECRET_PREFIX}{}", hex(&random_bytes::<24>()?));
        let active: Vec<usize> = connections
            .connections
            .iter()
            .enumerate()
            .filter(|(_, c)| c.agent_id == agent.id && is_active(c))
            .map(|(i, _)| i)
            .collect();
        if !active.is_empty() && !new.replace {
            return Err(AgpjError::AgentBusy {
                agent: agent.id.clone(),
            });
        }
        let replaced: Vec<String> = active
            .iter()
            .map(|&i| connections.connections[i].id.clone())
            .collect();
        for &i in &active {
            let old = &mut connections.connections[i];
            old.revoked_at = Some(now);
            old.replaced_by = Some(id.clone());
        }
        let record = ConnectionRecord {
            id,
            agent_id: agent.id.clone(),
            secret_digest: digest_of(&secret),
            origin: new.origin,
            tool: new.tool.to_string(),
            session_label: new.session_label.to_string(),
            issued_at: now,
            last_activity_at: now,
            revoked_at: None,
            replaced_by: None,
        };
        connections.connections.push(record.clone());
        store_secret(&secret)?;
        // The tasks go back to waiting first: if the save by the caller fails, the old
        // connection is still the live one and nothing runs on a connection that was meant to
        // be replaced.
        for old in &replaced {
            self.pause_runs_locked(
                project,
                dir,
                |task| task.run_connection_id.as_deref() == Some(old.as_str()),
                "The agent was switched to another session; the task is waiting.",
                now,
            )?;
        }
        Ok((record, secret))
    }

    /// Open a connection for a session the board is about to launch for `agent_id`, without a
    /// code. The agent's earlier active connection, if any, is replaced. The secret is returned
    /// once; the board keeps only its digest, so it must travel to the session in its
    /// environment and nowhere else.
    pub fn open_board_connection(
        &self,
        project: &ProjectId,
        agent_id: &str,
        tool: &str,
        session_label: &str,
        now: DateTime<Utc>,
    ) -> Result<Connected, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let agents: AgentsFile = load(shared, &agents_path(&dir))?;
        let agent = find_agent(&agents, agent_id)?.clone();
        if agent.archived_at.is_some() {
            return Err(AgpjError::AgentNotFound { agent: agent.id });
        }
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let (record, secret) = self.install_connection_locked(
            project,
            &dir,
            &mut connections,
            NewConnection {
                agent: &agent,
                origin: ConnectionOrigin::Board,
                tool,
                session_label,
                replace: true,
            },
            now,
            |_| Ok(()),
        )?;
        save(shared, &connections_path(&dir), &connections)?;
        Ok(Connected {
            agent: view_of(&agent, &connections),
            connection: ConnectionView::from(&record),
            secret,
        })
    }

    /// The run a board-opened connection belonged to has ended or was stopped: its running
    /// tasks go back to waiting and the connection is revoked, so its secret works no more.
    /// A connection that is already gone is not an error.
    pub fn revoke_board_connection(
        &self,
        project: &ProjectId,
        connection_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let Some(record) = connections
            .connections
            .iter_mut()
            .find(|c| c.id == connection_id && is_active(c))
        else {
            return Ok(Vec::new());
        };
        record.revoked_at = Some(now);
        let paused = self.pause_runs_locked(
            project,
            &dir,
            |task| task.run_connection_id.as_deref() == Some(connection_id),
            "The board's session ended; the task is waiting.",
            now,
        )?;
        save(shared, &connections_path(&dir), &connections)?;
        Ok(paused)
    }
}
