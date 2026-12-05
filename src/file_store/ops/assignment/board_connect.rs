//! Connections the board itself opens for the sessions it launches, and the shared part of
//! creating any connection.

use super::*;

/// What a new connection is made for.
pub(super) struct NewConnection<'a> {
    pub(super) agent: &'a AgentRecord,
    pub(super) tool: &'a str,
    pub(super) session_label: &'a str,
    /// The board run it belongs to; `None` for the agent's session connection.
    pub(super) run: Option<RunScope>,
    /// The attempt the board opened it for, when the board launches the session itself.
    pub(super) attempt_id: Option<i64>,
}

/// Whether an active connection of the agent is replaced by a new one opened for `run`. A
/// session connection replaces the agent's earlier session connection; the run of a card or an
/// epic replaces only the earlier run of the same card or epic; a request's planning run
/// replaces nothing. So the runs of different cards of one agent never cut each other off. A
/// planning run's connection ends with its attempt (`release_run_connection`), so they do not
/// pile up.
fn replaced_by_new(old: &ConnectionRecord, run: Option<&RunScope>) -> bool {
    match run {
        None => old.run.is_none(),
        Some(RunScope::Request { .. }) => false,
        Some(run) => old.run.as_ref() == Some(run),
    }
}

impl FileStore {
    /// Add a new connection to `connections` under the project lock the caller holds, revoking
    /// the agent's earlier active connections it replaces (see [`replaced_by_new`]) and putting
    /// their running tasks back to waiting. `store_secret` gets the new secret before anything
    /// is saved; the caller saves `connections` afterwards.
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
        let reason = match new.run {
            Some(RunScope::Card { .. } | RunScope::Epic { .. }) => (
                "The board started this task again in a new session; the task is waiting.",
                "ボードが新しいセッションでこのタスクを始め直したため、タスクを待機にしました。",
            ),
            _ => (
                "The agent was switched to another session; the task is waiting.",
                "エージェントが別のセッションに切り替わったため、タスクを待機にしました。",
            ),
        };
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
            run: new.run.clone(),
            attempt_id: new.attempt_id,
        };
        connections.connections.push(record.clone());
        store_secret(&secret)?;
        // The tasks go back to waiting before the caller saves: if that save fails, the old
        // connection is still the live one and nothing runs on a connection that was meant to
        // be replaced.
        self.revoke_locked(
            project,
            dir,
            connections,
            Some(&record.id),
            |c| {
                c.id != record.id
                    && is_agent_connection(c, &agent.id)
                    && replaced_by_new(c, new.run.as_ref())
            },
            reason,
            now,
        )?;
        Ok((record, secret))
    }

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

    /// Open a session connection for `agent_id`, without a code: the agent's one connection
    /// outside the board's runs. It replaces the agent's earlier session connection, if any,
    /// and leaves the connections of the board's runs alone. The secret is returned once; the
    /// board keeps only its digest, so it must travel to the session in its environment and
    /// nowhere else.
    pub fn open_board_connection(
        &self,
        project: &ProjectId,
        agent_id: &str,
        tool: &str,
        session_label: &str,
        now: DateTime<Utc>,
    ) -> Result<Connected, CliError> {
        self.open_connection(project, agent_id, tool, session_label, (None, None), now)
    }

    /// Open the connection of one board run for `agent_id`: the run of a card, an epic, or the
    /// planning run of a request. Every run has its own connection, so runs of the same agent go
    /// on side by side; only a new run of the same card replaces the earlier run's connection and
    /// puts its running card back to waiting. `attempt` is the attempt the board launches the
    /// session for, by which [`release_run_connection`](Self::release_run_connection) finds the
    /// connection again when the attempt ends.
    #[allow(clippy::too_many_arguments)]
    pub fn open_board_run_connection(
        &self,
        project: &ProjectId,
        agent_id: &str,
        tool: &str,
        session_label: &str,
        run: RunScope,
        attempt: Option<i64>,
        now: DateTime<Utc>,
    ) -> Result<Connected, CliError> {
        self.open_connection(
            project,
            agent_id,
            tool,
            session_label,
            (Some(run), attempt),
            now,
        )
    }

    fn open_connection(
        &self,
        project: &ProjectId,
        agent_id: &str,
        tool: &str,
        session_label: &str,
        (run, attempt_id): (Option<RunScope>, Option<i64>),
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
                run,
                attempt_id,
            },
            now,
            |_| Ok(()),
        )?;
        save_connections(shared, &dir, &connections)?;
        Ok(Connected {
            agent: view_of(&agent, &connections),
            connection: ConnectionView::from(&record),
            secret,
        })
    }

    /// The board has just launched the session of an AI card on `connection_id`, the connection
    /// it opened for the card's agent: a Todo card moves to Doing, with one history line in the
    /// card's language. The card's run state is not written: the board derives it from the run.
    /// A card in Doing, and a card that cannot take the change (a draft, archived, Backlog, Done,
    /// a person's card, another agent's card, one that waits for answers, or a connection that is
    /// gone), is left as it is. Returns whether the card changed.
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
            || lane != Column::Todo
        {
            return Ok(false);
        }
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        // The card's agent as the run took it: a card that names none runs as the default agent.
        let owner = resolve_agent_id_locked(shared, &dir, task.agent_id.as_deref())?;
        let on_connection = connections.connections.iter().any(|c| {
            c.id == connection_id
                && owner
                    .as_deref()
                    .is_some_and(|agent| is_agent_connection(c, agent))
        });
        if !on_connection || super::super::qa::task_waits(shared, project, task_id)? {
            return Ok(false);
        }
        let language = self.history_language(project, &task)?;
        // A Todo card without acceptance conditions is not moved to Doing; the run goes on.
        let markdown = if lane == Column::Todo {
            match self.ensure_ready_to_work(shared, project, &task, language) {
                Ok(markdown) => markdown,
                Err(CliError::AcceptanceRequired { .. }) => return Ok(false),
                Err(error) => return Err(error),
            }
        } else {
            None
        };
        let event = transition_event(Transition {
            language,
            kind: HistoryKind::Agent,
            reason: Some(language.text(
                "The board started the agent, so the task moved to Doing.",
                "ボードがエージェントを起動したため、進行中にしました。",
            )),
            from_task: Some(lane),
            to_task: Column::Doing,
            from_agent: Some(task.agent_status),
            to_agent: task.agent_status,
            at,
        })?;
        task.position = super::super::lane_end(shared, project, Column::Doing)?;
        task.task_status = Column::Doing;
        task.task_status_changed_at = at;
        task.updated_at = at;
        task.history.push(event);
        save_task_with_markdown(shared, &dir, &task, markdown.as_deref())?;
        Ok(true)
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
