//! Giving a task to an agent (and with it every open card of its epic), and putting running
//! tasks back to waiting.

use super::*;

impl FileStore {
    /// Give a task to an agent. A person's action: the web UI calls it, and so do the
    /// orchestrator's `assign` and the API. The generation goes up, and a running task goes back
    /// to waiting.
    ///
    /// The cards of an epic share one agent, because one session runs the whole epic. So when the
    /// card belongs to an epic and is not Done, every open AI card of the epic (not Done, not
    /// archived) takes the same agent, in one change under the project lock. While any of them
    /// runs, nothing changes and the change is refused with `epic_card_running`.
    ///
    /// Whether a card runs is the state the board shows: `put_run_state` puts the state derived
    /// from the board's runs on the cards, under the lock. A card the board runs and shows Running
    /// keeps its agent: the change is refused with `card_running` (`epic_card_running` for an
    /// epic). A card the board does not run is judged by its stored state, so a card a session
    /// reported Running goes back to waiting.
    pub fn assign_task_agent(
        &self,
        project: &ProjectId,
        id: i64,
        agent_id: Option<&str>,
        put_run_state: PutRunState<'_>,
        now: DateTime<Utc>,
    ) -> Result<crate::business::store::model::TaskView, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        let to = checked_agent(shared, &dir, &task, agent_id)?;
        let agents: AgentsFile = load(shared, &agents_path(&dir))?;
        let epic = task
            .epic_id
            .clone()
            .filter(|_| task.task_status != Column::Done);
        let Some(epic) = epic else {
            if task.agent_id.as_deref() != Some(to) {
                if !running_on_board(shared, project, [id], put_run_state).is_empty() {
                    return Err(CliError::CardRunning { id });
                }
                let mut task = task;
                self.reassign(project, &agents, &mut task, to, Note::Direct, now)?;
                save_task(shared, &dir, &task)?;
            }
            return reader::read_task_locked(shared, project, id);
        };
        let mut cards = vec![task];
        for other in reader::task_ids(&dir)? {
            if other == id {
                continue;
            }
            // A card that cannot be read cannot be changed either, so it does not hold the rest up.
            let Ok(card) = reader::read_task_strict(shared, project, other) else {
                continue;
            };
            if card.epic_id.as_deref() == Some(epic.as_str())
                && card.archived_at.is_none()
                && card.task_status != Column::Done
                && card.assignee == Assignee::Ai
            {
                cards.push(card);
            }
        }
        if cards
            .iter()
            .all(|card| card.agent_id.as_deref() == Some(to))
        {
            return reader::read_task_locked(shared, project, id);
        }
        let on_board = running_on_board(
            shared,
            project,
            cards.iter().map(|card| card.id),
            put_run_state,
        );
        if let Some(running) = cards
            .iter()
            .filter(|card| card.agent_status == RunState::Running || on_board.contains(&card.id))
            .map(|card| card.id)
            .min()
        {
            return Err(CliError::EpicCardRunning { id: running });
        }
        let mut changed = Vec::new();
        for (index, mut card) in cards.into_iter().enumerate() {
            if card.agent_id.as_deref() == Some(to) {
                continue;
            }
            let before = card.clone();
            let note = if index == 0 { Note::Direct } else { Note::Epic };
            self.reassign(project, &agents, &mut card, to, note, now)?;
            changed.push((before, card));
        }
        // The cards change together: when one save fails, the ones already saved are put back.
        let _exempt = exempt();
        for (saved, (_, card)) in changed.iter().enumerate() {
            if let Err(error) = save_task(shared, &dir, card) {
                for (before, _) in &changed[..saved] {
                    let _ = save_task(shared, &dir, before);
                }
                return Err(error);
            }
        }
        reader::read_task_locked(shared, project, id)
    }

    /// Give one card alone to an agent, for a bulk change that goes card by card: under the same
    /// lock, a task that is Done by now is refused with `task_status_changed`, so a card that
    /// finished while the batch ran is left alone, and a card the board runs and shows Running is
    /// refused with `card_running`.
    pub(super) fn assign_task_agent_inner(
        &self,
        project: &ProjectId,
        id: i64,
        agent_id: Option<&str>,
        put_run_state: PutRunState<'_>,
        now: DateTime<Utc>,
    ) -> Result<crate::business::store::model::TaskView, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        if task.archived_at.is_none() && task.task_status == Column::Done {
            return Err(CliError::TaskStatusChanged {
                id,
                current: Column::Done.as_str(),
            });
        }
        let to = checked_agent(shared, &dir, &task, agent_id)?;
        if task.agent_id.as_deref() != Some(to) {
            if !running_on_board(shared, project, [id], put_run_state).is_empty() {
                return Err(CliError::CardRunning { id });
            }
            let agents: AgentsFile = load(shared, &agents_path(&dir))?;
            self.reassign(project, &agents, &mut task, to, Note::Direct, now)?;
            save_task(shared, &dir, &task)?;
        }
        reader::read_task_locked(shared, project, id)
    }

    /// Give `task` to the agent `to` in memory, with one history entry: the generation goes up,
    /// and a running task goes back to waiting. The caller saves it.
    fn reassign(
        &self,
        project: &ProjectId,
        agents: &AgentsFile,
        task: &mut TaskFile,
        to: &str,
        note: Note,
        now: DateTime<Utc>,
    ) -> Result<(), CliError> {
        let at = stamp(now);
        let name_of = |stored: Option<&str>| -> String {
            agents
                .agent_of_card(stored)
                .and_then(|id| agents.agents.iter().find(|a| a.id == id))
                .map_or_else(|| "(none)".to_string(), |a| a.name.clone())
        };
        let from_name = name_of(task.agent_id.as_deref());
        let to_name = name_of(Some(to));
        let language = self.history_language(project, task)?;
        let running = task.agent_status == RunState::Running;
        // One entry says who changed to whom; the lane stays where it is. A run that was in
        // progress goes back to waiting in the same entry.
        let (english, japanese) = match note {
            Note::Epic => (
                format!("A card of the epic changed its agent, so the agent is now {to_name}."),
                format!("エピックのカードの担当が変わったため、担当を {to_name} にしました"),
            ),
            Note::Direct if running => (
                format!("Changed the agent from {from_name} to {to_name}; the run is waiting."),
                format!("担当を{from_name}から{to_name}に変更しました。実行は待機中に戻りました。"),
            ),
            Note::Direct => (
                format!("Changed the agent from {from_name} to {to_name}."),
                format!("担当を{from_name}から{to_name}に変更しました。"),
            ),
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
        task.agent_id = Some(to.to_string());
        task.assignment_generation += 1;
        if running {
            task.agent_status = RunState::Paused;
            task.agent_status_changed_at = at;
        }
        task.history.push(event);
        task.run_connection_id = None;
        task.updated_at = at;
        Ok(())
    }

    /// Pause the running tasks that `select` picks, with one history entry each. The project
    /// lock is held by the caller. `reason` is the English and the Japanese sentence; each task
    /// gets the one in its history language. Returns the IDs.
    ///
    /// It reads the stored state on purpose: it writes the stored state, and a card the board runs
    /// never stores Running, since its state follows the run, which the board stops itself.
    pub(super) fn pause_runs_locked(
        &self,
        project: &ProjectId,
        dir: &std::path::Path,
        select: impl Fn(&TaskFile) -> bool,
        reason: (&str, &str),
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
        let shared = self.shared_dir();
        let _exempt = exempt();
        let mut paused = Vec::new();
        for id in reader::task_ids(dir)? {
            let Ok(mut task) = reader::read_task_strict(shared, project, id) else {
                continue;
            };
            if task.agent_status != RunState::Running
                || task.archived_at.is_some()
                || !select(&task)
            {
                continue;
            }
            let language = self.history_language(project, &task)?;
            let event = transition_event(Transition {
                language,
                kind: HistoryKind::Agent,
                reason: Some(language.text(reason.0, reason.1)),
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

/// Which history entry a card gets when its agent changes.
#[derive(Clone, Copy)]
enum Note {
    /// A person changed this card.
    Direct,
    /// Another card of the same epic changed, and this one follows it.
    Epic,
}

/// The agent a card may be given: a live agent of the project, for a live AI card.
fn checked_agent<'a>(
    shared: &std::path::Path,
    dir: &std::path::Path,
    task: &TaskFile,
    agent_id: Option<&'a str>,
) -> Result<&'a str, CliError> {
    if task.archived_at.is_some() {
        return Err(CliError::TaskArchived { id: task.id });
    }
    if task.assignee != Assignee::Ai {
        return Err(CliError::NotAssignee { id: task.id });
    }
    let Some(agent_id) = agent_id else {
        return Err(CliError::InvalidValue {
            field: "agentId".into(),
            reason: "An AI task always has an agent.".into(),
        });
    };
    let agents: AgentsFile = load(shared, &agents_path(dir))?;
    let agent = find_agent(&agents, agent_id)?;
    if agent.archived_at.is_some() {
        return Err(CliError::AgentNotFound {
            agent: agent_id.into(),
        });
    }
    Ok(agent_id)
}
