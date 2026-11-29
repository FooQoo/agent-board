//! Giving a task to an agent, and putting running tasks back to waiting.

use super::*;

impl FileStore {
    /// Give a task to an agent, or take its agent away. A person's action: the web UI calls it.
    /// The generation goes up, and a running task goes back to waiting.
    pub fn assign_task_agent(
        &self,
        project: &ProjectId,
        id: i64,
        agent_id: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<crate::file_store::model::TaskView, AgpjError> {
        self.assign_task_agent_inner(project, id, agent_id, now, false)
    }

    /// [`Self::assign_task_agent`] for a bulk change: under the same lock, a task that is Done
    /// by now is refused with `task_status_changed`, so a card that finished while the batch
    /// ran is left alone.
    pub(super) fn assign_task_agent_inner(
        &self,
        project: &ProjectId,
        id: i64,
        agent_id: Option<&str>,
        now: DateTime<Utc>,
        refuse_done: bool,
    ) -> Result<crate::file_store::model::TaskView, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        if task.archived_at.is_some() {
            return Err(AgpjError::TaskArchived { id });
        }
        if refuse_done && task.task_status == Column::Done {
            return Err(AgpjError::TaskStatusChanged {
                id,
                current: Column::Done,
            });
        }
        if task.assignee != Assignee::Ai {
            return Err(AgpjError::NotAssignee { id });
        }
        match agent_id {
            Some(agent_id) => {
                let agents: AgentsFile = load(shared, &agents_path(&dir))?;
                let agent = find_agent(&agents, agent_id)?;
                if agent.archived_at.is_some() {
                    return Err(AgpjError::AgentNotFound {
                        agent: agent_id.into(),
                    });
                }
            }
            None => {
                return Err(AgpjError::InvalidValue {
                    field: "agentId".into(),
                    reason: "An AI task always has an agent.".into(),
                });
            }
        }
        let at = stamp(now);
        if task.agent_id.as_deref() == agent_id {
            return reader::read_task_locked(shared, project, id);
        }
        let agents: AgentsFile = load(shared, &agents_path(&dir))?;
        let name_of = |stored: Option<&str>| -> String {
            let resolved = stored.map(str::to_string).or_else(|| {
                agents
                    .agents
                    .iter()
                    .find(|a| a.is_default && a.archived_at.is_none())
                    .map(|a| a.id.clone())
            });
            resolved
                .and_then(|id| agents.agents.iter().find(|a| a.id == id))
                .map_or_else(|| "(none)".to_string(), |a| a.name.clone())
        };
        let from_name = name_of(task.agent_id.as_deref());
        let to_name = name_of(agent_id);
        let language = self.history_language(project, &task)?;
        let running = task.agent_status == RunState::Running;
        // One entry says who changed to whom; the lane stays where it is. A run that was in
        // progress goes back to waiting in the same entry.
        let english = if running {
            format!("Changed the agent from {from_name} to {to_name}; the run is waiting.")
        } else {
            format!("Changed the agent from {from_name} to {to_name}.")
        };
        let japanese = if running {
            format!("担当を{from_name}から{to_name}に変更しました。実行は待機中に戻りました。")
        } else {
            format!("担当を{from_name}から{to_name}に変更しました。")
        };
        let reason = language.text(&english, &japanese).to_owned();
        let event = transition_event(Transition {
            language,
            kind: HistoryKind::Agent,
            reason: Some(&reason),
            from_task: Some(task.task_status),
            to_task: task.task_status,
            from_agent: Some(task.agent_status),
            to_agent: if running {
                RunState::Paused
            } else {
                task.agent_status
            },
            at,
        })?;
        task.agent_id = agent_id.map(str::to_string);
        task.assignment_generation += 1;
        if running {
            task.agent_status = RunState::Paused;
            task.agent_status_changed_at = at;
        }
        task.history.push(event);
        task.run_connection_id = None;
        task.updated_at = at;
        save_task(shared, &dir, &task)?;
        reader::read_task_locked(shared, project, id)
    }

    /// Pause the running tasks that `select` picks, with one history entry each. The project
    /// lock is held by the caller. Returns the IDs.
    pub(super) fn pause_runs_locked(
        &self,
        project: &ProjectId,
        dir: &std::path::Path,
        select: impl Fn(&TaskFile) -> bool,
        reason: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, AgpjError> {
        let shared = self.shared_dir();
        let _exempt = exempt();
        let mut paused = Vec::new();
        for id in reader::task_ids(dir)? {
            let Ok(mut task) = reader::read_task_strict(shared, project, id) else {
                continue;
            };
            if task.agent_status != RunState::Running
                || task.run_connection_id.is_none()
                || task.archived_at.is_some()
                || !select(&task)
            {
                continue;
            }
            let event = transition_event(Transition {
                language: self.history_language(project, &task)?,
                kind: HistoryKind::Agent,
                reason: Some(reason),
                from_task: Some(task.task_status),
                to_task: task.task_status,
                from_agent: Some(RunState::Running),
                to_agent: RunState::Paused,
                at: now,
            })?;
            task.agent_status = RunState::Paused;
            task.agent_status_changed_at = now;
            task.run_connection_id = None;
            task.updated_at = now;
            task.history.push(event);
            save_task(shared, dir, &task)?;
            paused.push(id);
        }
        Ok(paused)
    }
}
