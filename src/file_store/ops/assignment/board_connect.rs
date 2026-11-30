//! Connections the board itself opens for the sessions it launches, and the shared part of
//! creating any connection.

use super::*;

/// What a new connection is made for.
pub(super) struct NewConnection<'a> {
    pub(super) agent: &'a AgentRecord,
    pub(super) tool: &'a str,
    pub(super) session_label: &'a str,
}

impl FileStore {
    /// Add a new connection to `connections` under the project lock the caller holds, revoking
    /// the agent's earlier active ones and putting their running tasks back to waiting. `store_secret` gets the new secret before anything is saved; the caller
    /// saves `connections` afterwards.
    pub(super) fn install_connection_locked(
        &self,
        project: &ProjectId,
        dir: &std::path::Path,
        connections: &mut ConnectionsFile,
        new: NewConnection<'_>,
        now: DateTime<Utc>,
        store_secret: impl FnOnce(&str) -> Result<(), CliError>,
    ) -> Result<(ConnectionRecord, String), CliError> {
        let agent = new.agent;
        let id = format!("C-{}", hex(&random_bytes::<6>()?));
        let secret = format!("{SECRET_PREFIX}{}", hex(&random_bytes::<24>()?));
        let active: Vec<usize> = connections
            .connections
            .iter()
            .enumerate()
            .filter(|(_, c)| is_agent_connection(c, &agent.id))
            .map(|(i, _)| i)
            .collect();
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
            role: ConnectionRole::Agent,
            agent_id: Some(agent.id.clone()),
            secret_digest: digest_of(&secret),
            tool: new.tool.to_string(),
            session_label: new.session_label.to_string(),
            session_key: None,
            working_folder: None,
            process_pid: None,
            process_fingerprint: None,
            approved_at: None,
            approved_via: None,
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
    ) -> Result<Connected, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let agents: AgentsFile = load(shared, &agents_path(&dir))?;
        let agent = find_agent(&agents, agent_id)?.clone();
        if agent.archived_at.is_some() {
            return Err(CliError::AgentNotFound { agent: agent.id });
        }
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let (record, secret) = self.install_connection_locked(
            project,
            &dir,
            &mut connections,
            NewConnection {
                agent: &agent,
                tool,
                session_label,
            },
            now,
            |_| Ok(()),
        )?;
        save(shared, &connections_path(&dir), &connections)?;
        Ok(Connected {
            agent: view_of(&agent, &agents.default_agents, &connections),
            connection: ConnectionView::from(&record),
            secret,
        })
    }

    /// The board has just launched the session of an AI card on `connection_id`, the connection
    /// it opened for the card's agent: a Todo card moves to Doing, and a card in Doing that is not
    /// running yet runs on that connection, with one history line in the card's language. A card
    /// that cannot take the change (a draft, archived, Backlog, Done, a person's card, another
    /// agent's card, one that waits for answers, or a connection that is gone) is left as it is.
    /// Returns whether the card changed.
    pub fn mark_board_run_started(
        &self,
        project: &ProjectId,
        task_id: i64,
        connection_id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let mut task = reader::read_task_strict(shared, project, task_id)?;
        let lane = task.task_status;
        if task.assignee != Assignee::Ai
            || task.archived_at.is_some()
            || task.draft.is_some()
            || !matches!(lane, Column::Todo | Column::Doing)
            || task.agent_status == RunState::Running
        {
            return Ok(false);
        }
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let on_connection = connections.connections.iter().any(|c| {
            c.id == connection_id
                && task
                    .agent_id
                    .as_deref()
                    .is_some_and(|agent| is_agent_connection(c, agent))
        });
        if !on_connection || super::super::qa::task_waits(shared, project, task_id)? {
            return Ok(false);
        }
        let (english, japanese) = if lane == Column::Todo {
            (
                "The board started the agent, so the task moved to Doing and is running.",
                "ボードがエージェントを起動したため、進行中・稼働中にしました。",
            )
        } else {
            (
                "The board started the agent, so the task is running.",
                "ボードがエージェントを起動したため、稼働中にしました。",
            )
        };
        let language = self.history_language(project, &task)?;
        let event = transition_event(Transition {
            language,
            kind: HistoryKind::Agent,
            reason: Some(language.text(english, japanese)),
            from_task: Some(lane),
            to_task: Column::Doing,
            from_agent: Some(task.agent_status),
            to_agent: RunState::Running,
            at,
        })?;
        if lane == Column::Todo {
            task.position = super::super::lane_end(shared, project, Column::Doing)?;
            task.task_status = Column::Doing;
            task.task_status_changed_at = at;
        }
        task.agent_status = RunState::Running;
        task.agent_status_changed_at = at;
        task.run_connection_id = Some(connection_id.to_owned());
        task.updated_at = at;
        task.history.push(event);
        save_task(shared, &dir, &task)?;
        Ok(true)
    }

    /// The run a board-opened connection belonged to has ended or was stopped: its running
    /// tasks go back to waiting and the connection is revoked, so its secret works no more.
    /// A connection that is already gone is not an error.
    pub fn revoke_board_connection(
        &self,
        project: &ProjectId,
        connection_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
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
