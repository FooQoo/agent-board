//! Connection codes, connections, and what a session ending does.

use super::*;

/// The ID of an agent's active connection, read under a project lock the caller holds.
pub(in crate::file_store::ops) fn active_connection_locked(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    agent_id: &str,
) -> Result<Option<String>, AgpjError> {
    let connections: ConnectionsFile = load(shared, &connections_path(project_dir))?;
    Ok(connections
        .connections
        .iter()
        .find(|c| c.agent_id == agent_id && is_active(c))
        .map(|c| c.id.clone()))
}

/// [`active_connection_locked`] for a resume: a connection that has shown no activity for
/// [`STALE_RUN_SECONDS`] does not count, because the next stale-run sweep would pause the run again.
pub(in crate::file_store::ops) fn fresh_connection_locked(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    agent_id: &str,
    now: DateTime<Utc>,
) -> Result<Option<String>, AgpjError> {
    let connections: ConnectionsFile = load(shared, &connections_path(project_dir))?;
    let limit = Duration::seconds(STALE_RUN_SECONDS);
    Ok(connections
        .connections
        .iter()
        .find(|c| c.agent_id == agent_id && is_active(c) && now - c.last_activity_at <= limit)
        .map(|c| c.id.clone()))
}

impl FileStore {
    /// Issue a one-time connection code for an agent. A plain code is refused while the agent
    /// has an active connection (`agent_busy`); a switch code replaces it when exchanged.
    pub fn issue_connect_code(
        &self,
        project: &ProjectId,
        agent_id: &str,
        switch: bool,
        now: DateTime<Utc>,
    ) -> Result<IssuedCode, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let agents: AgentsFile = load(shared, &agents_path(&dir))?;
        let agent = find_agent(&agents, agent_id)?;
        if agent.archived_at.is_some() {
            return Err(AgpjError::AgentNotFound {
                agent: agent_id.into(),
            });
        }
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let busy = connections
            .connections
            .iter()
            .any(|c| c.agent_id == agent_id && is_active(c));
        if busy && !switch {
            return Err(AgpjError::AgentBusy {
                agent: agent_id.into(),
            });
        }
        let now = stamp(now);
        connections
            .codes
            .retain(|c| c.expires_at > now && c.agent_id != agent_id);
        let code = new_code()?;
        let expires_at = now + Duration::minutes(CONNECT_CODE_MINUTES);
        connections.codes.push(ConnectCode {
            digest: digest_of(&code),
            agent_id: agent_id.into(),
            switch,
            expires_at,
        });
        save(shared, &connections_path(&dir), &connections)?;
        Ok(IssuedCode {
            agent_id: agent_id.into(),
            code,
            expires_at,
        })
    }

    /// Exchange a connection code for a connection. A switch code revokes the agent's earlier
    /// connection in the same save and puts its running tasks back to waiting; a plain code
    /// never takes over a live connection.
    pub fn exchange_connect_code(
        &self,
        project: &ProjectId,
        code: &str,
        origin: ConnectionOrigin,
        tool: &str,
        session_label: &str,
        now: DateTime<Utc>,
    ) -> Result<Connected, AgpjError> {
        self.exchange_connect_code_storing(project, code, origin, tool, session_label, now, |_| {
            Ok(())
        })
    }

    /// [`FileStore::exchange_connect_code`] that hands the new secret to `store_secret` under
    /// the project lock before anything is saved. When it fails, nothing changes: the code stays
    /// valid, no connection becomes active, and the earlier state is untouched. The connection
    /// turns active only in the save after the secret is safely kept.
    #[allow(clippy::too_many_arguments)]
    pub fn exchange_connect_code_storing(
        &self,
        project: &ProjectId,
        code: &str,
        origin: ConnectionOrigin,
        tool: &str,
        session_label: &str,
        now: DateTime<Utc>,
        store_secret: impl FnOnce(&str) -> Result<(), AgpjError>,
    ) -> Result<Connected, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let digest = digest_of(&normalize_code(code));
        let Some(position) = connections.codes.iter().position(|c| c.digest == digest) else {
            return Err(AgpjError::ConnectCodeInvalid);
        };
        let issued = connections.codes.remove(position);
        if issued.expires_at <= now {
            save(shared, &connections_path(&dir), &connections)?;
            return Err(AgpjError::ConnectCodeInvalid);
        }
        let agents: AgentsFile = load(shared, &agents_path(&dir))?;
        let agent = find_agent(&agents, &issued.agent_id)?.clone();
        if agent.archived_at.is_some() {
            return Err(AgpjError::AgentNotFound { agent: agent.id });
        }
        let (record, secret) = self.install_connection_locked(
            project,
            &dir,
            &mut connections,
            NewConnection {
                agent: &agent,
                origin,
                tool,
                session_label,
                replace: issued.switch,
            },
            now,
            store_secret,
        )?;
        save(shared, &connections_path(&dir), &connections)?;
        Ok(Connected {
            agent: view_of(&agent, &connections),
            connection: ConnectionView::from(&record),
            secret,
        })
    }

    /// Check a secret and, at most every half minute, record the activity. Used by commands that
    /// only need to know which connection they are.
    pub fn verify_connection(
        &self,
        project: &ProjectId,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<Verified, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        verify_locked(shared, &dir, secret, stamp(now))
    }

    /// A session ended: its running tasks go back to waiting. The connection stays, so the same
    /// session can resume; the person revokes it by switching.
    pub fn end_connection_session(
        &self,
        project: &ProjectId,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let verified = verify_locked(shared, &dir, secret, now)?;
        self.pause_runs_locked(
            project,
            &dir,
            |task| task.run_connection_id.as_deref() == Some(verified.connection_id.as_str()),
            "The session ended; the task is waiting.",
            now,
        )
    }

    /// A session leaves its agent on purpose: its running tasks go back to waiting and the
    /// connection is revoked without a replacement, so the agent is free again (a plain code
    /// works, and an agent with nothing in Doing can be deleted).
    pub fn disconnect_session(
        &self,
        project: &ProjectId,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let verified = verify_locked(shared, &dir, secret, now)?;
        let paused = self.pause_runs_locked(
            project,
            &dir,
            |task| task.run_connection_id.as_deref() == Some(verified.connection_id.as_str()),
            "The session disconnected from the agent; the task is waiting.",
            now,
        )?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        if let Some(record) = connections
            .connections
            .iter_mut()
            .find(|c| c.id == verified.connection_id)
        {
            record.revoked_at = Some(now);
        }
        save(shared, &connections_path(&dir), &connections)?;
        Ok(paused)
    }

    /// The active connection of an agent, if it has one.
    pub fn active_connection_of(
        &self,
        project: &ProjectId,
        agent_id: &str,
    ) -> Result<Option<String>, AgpjError> {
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
    ) -> Result<Vec<i64>, AgpjError> {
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
                    Some(c) => !is_active(c) || now - c.last_activity_at > limit,
                    None => true,
                }
            },
            "The session shows no activity; the task is waiting.",
            now,
        )
    }
}
