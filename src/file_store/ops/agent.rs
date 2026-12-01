//! Agent operations: lane moves and run states.
//!
//! A lane move returns the task to idle; the questions a task refers to stay. A run-state
//! change keeps the lane. A completion report is an idle state in Doing, so
//! the task stays in Doing until the coordinator moves it.

use chrono::{DateTime, Utc};

use super::super::FileStore;
use super::super::model::TaskView;
use super::super::reader;
use super::acceptance_check::ensure_acceptance_met;
use super::send::{check_sender, open_questions};
use super::{
    HistoryKind, Transition, ensure_ai_task_not_done, lane_end, lock_project,
    save_task_with_markdown, stamp, task_waits, transition_event,
};
use crate::domain::{Actor, ChangeContext, Changed, Column, Draft, ProjectId, RunState};
use crate::error::CliError;

/// Who moves: the CLI (drafts stay), the CLI with the open questions confirmed (`--force`), a
/// person in the Web UI, or that person after confirming the open questions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MoveMode {
    Agent,
    AgentConfirmed,
    User,
    UserConfirmed,
}

impl FileStore {
    /// Move a task to the end of a lane. A draft is refused for agents.
    pub fn move_work_task(
        &self,
        project: &ProjectId,
        id: i64,
        to: Column,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.move_task(project, id, to, None, ctx, now, MoveMode::Agent)
    }

    /// [`FileStore::move_work_task`] after a person confirmed the open questions of a card
    /// leaving the Backlog (`mv --force`).
    pub fn move_work_task_confirmed(
        &self,
        project: &ProjectId,
        id: i64,
        to: Column,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.move_task(project, id, to, None, ctx, now, MoveMode::AgentConfirmed)
    }

    /// The same move for a user in the Web UI: drafts can be moved.
    pub fn move_work_task_for_user(
        &self,
        project: &ProjectId,
        id: i64,
        to: Column,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.move_task(project, id, to, None, ctx, now, MoveMode::User)
    }

    /// [`FileStore::move_work_task_for_user`] for a move that names the status it started from:
    /// a task that is no longer there is `task_status_changed`, so the history never records a
    /// transition from a status the user did not see.
    pub fn move_work_task_for_user_from(
        &self,
        project: &ProjectId,
        id: i64,
        from: Column,
        to: Column,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.move_task(project, id, to, Some(from), ctx, now, MoveMode::User)
    }

    /// [`FileStore::move_work_task_for_user_from`] after the person confirmed open questions.
    pub fn move_work_task_for_user_confirmed(
        &self,
        project: &ProjectId,
        id: i64,
        from: Column,
        to: Column,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.move_task(
            project,
            id,
            to,
            Some(from),
            ctx,
            now,
            MoveMode::UserConfirmed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn move_task(
        &self,
        project: &ProjectId,
        id: i64,
        to: Column,
        from: Option<Column>,
        ctx: ChangeContext,
        now: DateTime<Utc>,
        mode: MoveMode,
    ) -> Result<Changed<TaskView>, CliError> {
        let block_drafts = matches!(mode, MoveMode::Agent | MoveMode::AgentConfirmed);
        let ack = matches!(mode, MoveMode::UserConfirmed | MoveMode::AgentConfirmed);
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        if let Some(from) = from
            && task.task_status != from
        {
            return Err(CliError::TaskStatusChanged {
                id,
                current: task.task_status,
            });
        }
        ensure_ai_task_not_done(&task, ctx.actor)?;
        super::assignment::ensure_session_may_write(shared, &project_dir, &task)?;
        if block_drafts && let Some(draft) = task.draft {
            return Err(draft_refusal(id, draft));
        }
        if task.task_status == Column::Backlog && to != Column::Backlog {
            // Only a send leaves the Backlog: a move to Todo is the send (the one function the Web
            // UI's send route calls too); Doing and Done follow its rules, then move like any card.
            if to == Column::Todo {
                return self.send_task_locked(project, &project_dir, task, &ctx, ack, now);
            }
            if ctx.actor != Actor::Human {
                return Err(CliError::TaskInBacklog { id });
            }
            if task.draft == Some(Draft::Human) {
                return Err(CliError::TaskIsDraft { id });
            }
            check_sender(Actor::Human, ack, open_questions(shared, project, &[id])?)?;
        }
        if to == Column::Backlog && task.task_status != Column::Backlog {
            // Taking a card back to the Backlog is a person's decision, and only
            // for a card nobody has started.
            if ctx.actor == Actor::Ai {
                return Err(CliError::HumanOnly {
                    action: "moving a card back to the Backlog".into(),
                });
            }
            if task.task_status != Column::Todo
                || task.agent_status != RunState::Idle
                || !task.results.is_empty()
            {
                return Err(CliError::InvalidValue {
                    field: "to".into(),
                    reason:
                        "Only a Todo card that has not been started can go back to the Backlog."
                            .into(),
                });
            }
        }
        if ctx.actor == Actor::Ai && to == Column::Done && task.task_status != Column::Done {
            ensure_acceptance_met(shared, project, id)?;
            if task_waits(shared, project, id)? {
                return Err(CliError::QuestionsUnanswered { id });
            }
        }
        if ctx.actor == Actor::Ai && task.task_status == Column::Doing && to == Column::Todo {
            return Err(CliError::HumanOnly {
                action: "moving a task from Doing back to Todo".into(),
            });
        }
        // An AI card needs a condition before it is in Todo or Doing; checked before the agent's
        // connection, so the refusal names what the card lacks.
        let markdown = if matches!(to, Column::Todo | Column::Doing) && task.task_status != to {
            let language = self.history_language(project, &task)?;
            self.ensure_ready_to_work(shared, project, &task, language)?
        } else {
            None
        };
        if to == Column::Doing
            && task.task_status != Column::Doing
            && let Some(agent_id) = task.agent_id.as_deref()
        {
            super::assignment::ensure_agent_live_locked(shared, &project_dir, agent_id)?;
        }
        if task.task_status == to {
            return Ok(Changed {
                value: reader::read_task_locked(shared, project, id)?,
                changed: false,
            });
        }
        let at = stamp(now);
        let position = lane_end(shared, project, to)?;
        // Running and paused exist only in Doing, so a task that enters or leaves it is idle.
        let next_state = RunState::Idle;
        let event = transition_event(Transition {
            language: self.history_language(project, &task)?,
            kind: HistoryKind::Lane,
            reason: Some(&ctx.reason),
            from_task: Some(task.task_status),
            to_task: to,
            from_agent: Some(task.agent_status),
            to_agent: next_state,
            at,
        })?;
        if task.agent_status != next_state {
            task.agent_status_changed_at = at;
        }
        task.task_status = to;
        task.task_status_changed_at = at;
        task.position = position;
        task.agent_status = next_state;
        task.run_connection_id = None;
        task.updated_at = at;
        task.history.push(event);
        if to == Column::Done {
            self.save_done_task(project, &project_dir, &mut task, now, None)?;
        } else {
            save_task_with_markdown(shared, &project_dir, &task, markdown.as_deref())?;
        }
        Ok(Changed {
            value: reader::read_task_locked(shared, project, id)?,
            changed: true,
        })
    }
}

/// The refusal of a move or state change on a draft: a person's own draft waits for its
/// owner to finalize it.
pub(super) fn draft_refusal(id: i64, draft: crate::domain::Draft) -> CliError {
    match draft {
        crate::domain::Draft::Human => CliError::TaskIsDraft { id },
    }
}
