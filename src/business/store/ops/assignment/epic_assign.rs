//! Handing every open card of an epic to one agent, with a per-card report.

use serde::Serialize;

use super::*;
use crate::business::store::validate::EpicId;

/// What happened to one card of the epic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EpicAssignState {
    /// The card now belongs to the agent (or, in a dry run, would).
    Reassigned,
    /// The card already belonged to the agent; nothing changed.
    Already,
    /// The card was left alone; `reason` says why.
    Skipped,
}

/// An agent as the report names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRef {
    pub id: String,
    pub name: String,
}

/// One card of the epic: who had it, who has it now, and what became of the change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicAssignRow {
    pub id: i64,
    pub title: String,
    pub task_status: Column,
    pub from_agent: Option<AgentRef>,
    pub to_agent: Option<AgentRef>,
    pub state: EpicAssignState,
    /// Why the card was skipped: an error code, or `done`, `archived`, `not_ai_task`.
    pub code: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicAssignReport {
    pub epic: String,
    pub agent: AgentRef,
    pub dry_run: bool,
    pub tasks: Vec<EpicAssignRow>,
}

impl FileStore {
    /// Give the open cards of an epic to one agent, each saved on its own with the same
    /// change as [`FileStore::assign_task_agent`] makes to one card: a card that fails is reported as skipped and the
    /// others go on. `agent` is an agent ID or the exact name of a live agent. Done, archived,
    /// and person cards are skipped, and so is a card the board runs and shows Running
    /// (`card_running`). With `dry_run`, nothing is written. A person's action: the
    /// caller must have confirmed it with a person.
    pub fn assign_epic_agent(
        &self,
        project: &ProjectId,
        epic: &EpicId,
        agent: &str,
        dry_run: bool,
        put_run_state: PutRunState<'_>,
        now: DateTime<Utc>,
    ) -> Result<EpicAssignReport, CliError> {
        self.assign_epic_agent_with(project, epic, agent, dry_run, put_run_state, now, &|_| {})
    }

    /// [`Self::assign_epic_agent`] with a callback that runs after the card list is read and
    /// before the first save, so a test can change a card in between.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn assign_epic_agent_with(
        &self,
        project: &ProjectId,
        epic: &EpicId,
        agent: &str,
        dry_run: bool,
        put_run_state: PutRunState<'_>,
        now: DateTime<Utc>,
        after_plan: &dyn Fn(&[i64]),
    ) -> Result<EpicAssignReport, CliError> {
        self.epic(project, epic)?;
        let agents = self.list_agents(project)?;
        let live = || agents.iter().filter(|a| a.archived_at.is_none());
        let by_id = live().find(|a| a.id == agent);
        let by_name = || {
            let mut named = live().filter(|a| a.name == agent);
            let first = named.next();
            if named.next().is_some() { None } else { first }
        };
        let target = by_id
            .or_else(by_name)
            .ok_or_else(|| CliError::AgentNotFound {
                agent: agent.into(),
            })?;
        let to = AgentRef {
            id: target.id.clone(),
            name: target.name.clone(),
        };
        let first_id = registered_agents(
            self.shared_dir(),
            &layout::project_dir(self.shared_dir(), project),
        )
        .agent_of_card(None);
        let name_of = |id: &str| AgentRef {
            id: id.to_string(),
            name: agents
                .iter()
                .find(|a| a.id == id)
                .map_or_else(|| "(none)".to_string(), |a| a.name.clone()),
        };
        let snapshot = self.snapshot(project)?;
        let mut tasks: Vec<_> = snapshot
            .tasks
            .iter()
            .filter(|t| t.epic_id.as_deref() == Some(epic.as_str()))
            .collect();
        tasks.sort_by_key(|t| t.id);
        let ids: Vec<i64> = tasks.iter().map(|t| t.id).collect();
        after_plan(&ids);
        // A person confirmed this change, so the session guard does not apply to it.
        let _exempt = exempt();
        let mut rows = Vec::new();
        for task in tasks {
            let from = task
                .agent_id
                .clone()
                .or_else(|| first_id.clone())
                .map(|id| name_of(&id));
            let mut row = EpicAssignRow {
                id: task.id,
                title: task.title.clone(),
                task_status: task.task_status,
                from_agent: from.clone(),
                to_agent: from.clone(),
                state: EpicAssignState::Skipped,
                code: None,
                reason: None,
            };
            let skip = |row: &mut EpicAssignRow, code: &str, reason: &str| {
                row.code = Some(code.into());
                row.reason = Some(reason.into());
            };
            if task.archived_at.is_some() {
                skip(&mut row, "archived", "The card is archived.");
            } else if task.task_status == Column::Done {
                skip(&mut row, "done", "The card is Done.");
            } else if task.assignee != Assignee::Ai {
                skip(&mut row, "not_ai_task", "The card is a person's card.");
            } else if from.as_ref().map(|f| f.id.as_str()) == Some(to.id.as_str()) {
                row.state = EpicAssignState::Already;
            } else if dry_run {
                // The preview names the cards the change would refuse, without taking the lock.
                if running_on_board(self.shared_dir(), project, [task.id], put_run_state).is_empty()
                {
                    row.state = EpicAssignState::Reassigned;
                    row.to_agent = Some(to.clone());
                } else {
                    let error = CliError::CardRunning { id: task.id };
                    skip(&mut row, error.code(), &error.message());
                }
            } else {
                match self.assign_task_agent_inner(
                    project,
                    task.id,
                    Some(&to.id),
                    put_run_state,
                    now,
                ) {
                    Ok(_) => {
                        row.state = EpicAssignState::Reassigned;
                        row.to_agent = Some(to.clone());
                    }
                    Err(error) => skip(&mut row, error.code(), &error.message()),
                }
            }
            rows.push(row);
        }
        Ok(EpicAssignReport {
            epic: epic.to_string(),
            agent: to,
            dry_run,
            tasks: rows,
        })
    }
}
