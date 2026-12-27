//! Changing a task's run state: the state a session reports with `agboard state`, or a person on
//! the board. The state is stored as given; nothing derives it.

use chrono::{DateTime, Utc};

use super::super::FileStore;
use super::super::model::TaskView;
use super::super::reader;
use super::{HistoryKind, Transition, lock_project, save_task, stamp, transition_event};
use crate::domain::{ChangeContext, Changed, ProjectId, RunState, check_run_report};
use crate::error::CliError;

impl FileStore {
    /// Change a task's run state. Only an AI-owned task in Doing can run or pause, and only
    /// idle to running, running to paused, and paused to running are allowed. A state that is
    /// already set is not a change, whatever the reason.
    pub fn set_agent_status(
        &self,
        project: &ProjectId,
        id: i64,
        state: RunState,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        check_run_report(&task.snapshot(), state, ctx.actor)?;
        if task.agent_status == state {
            return Ok(Changed {
                value: reader::read_task_locked(shared, project, id)?,
                changed: false,
            });
        }
        let at = stamp(now);
        let event = transition_event(Transition {
            language: self.history_language(project, &task)?,
            kind: HistoryKind::Agent,
            reason: Some(&ctx.reason),
            from_task: Some(task.task_status),
            to_task: task.task_status,
            from_agent: Some(task.agent_status),
            to_agent: state,
            at,
        })?;
        task.agent_status = state;
        task.agent_status_changed_at = at;
        task.updated_at = at;
        task.history.push(event);
        save_task(shared, &project_dir, &task)?;
        Ok(Changed {
            value: reader::read_task_locked(shared, project, id)?,
            changed: true,
        })
    }
}
