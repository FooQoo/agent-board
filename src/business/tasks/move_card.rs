//! Moving a card between lanes.
//!
//! A lane move returns the task to idle; the questions a task refers to stay. The rules are
//! `domain::plan_move`; this file reads the card, makes the checks that need the files, and
//! saves. A completion report is an idle state in Doing, so the task stays in Doing until the
//! coordinator moves it.

use chrono::{DateTime, Utc};

use super::send::open_questions;
use crate::business::decisions::task_waits;
use crate::business::results::acceptance_check::ensure_acceptance_met;
use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::business::store::ops::{
    HistoryKind, Transition, lane_end, lock_project, save_task_with_markdown, stamp,
    transition_event,
};
use crate::business::store::reader;
use crate::business::versions::names::{current_release, plan_release_in};
use crate::domain::{
    Actor, ChangeContext, Changed, Column, MoveMode, MovePlan, ProjectId, RunState,
    check_move_target, check_sender, plan_move,
};
use crate::error::CliError;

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
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        check_move_target(&task.snapshot(), from, ctx.actor)?;
        crate::business::store::ops::assignment::ensure_session_may_write(
            shared,
            &project_dir,
            &task,
        )?;
        let checks = match plan_move(&task.snapshot(), to, ctx.actor, mode)? {
            MovePlan::Send { confirmed } => {
                return self.send_task_locked(project, &project_dir, task, &ctx, confirmed, now);
            }
            MovePlan::Move(checks) => checks,
        };
        if checks.open_questions {
            check_sender(
                Actor::Human,
                checks.confirmed,
                open_questions(shared, project, &[id])?,
            )?;
        }
        if checks.ai_done {
            ensure_acceptance_met(shared, project, id)?;
            if task_waits(shared, project, id)? {
                return Err(CliError::QuestionsUnanswered { id });
            }
        }
        // An AI card needs a condition before it is in Todo or Doing; checked before the agent's
        // connection, so the refusal names what the card lacks.
        let markdown = if checks.ready_to_work {
            let language = self.history_language(project, &task)?;
            self.ensure_ready_to_work(shared, project, &task, language)?
        } else {
            None
        };
        if checks.agent_live
            && let Some(agent_id) = task.agent_id.as_deref()
        {
            crate::business::store::ops::assignment::ensure_agent_live_locked(
                shared,
                &project_dir,
                agent_id,
            )?;
        }
        if !checks.changes_lane {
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
        if to == Column::Todo {
            let release = current_release(shared, project)?;
            let language = self.history_language(project, &task)?;
            plan_release_in(&mut task, release.as_deref(), language, now)?;
        }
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
