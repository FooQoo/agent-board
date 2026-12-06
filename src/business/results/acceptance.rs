//! A person or connected agent checking one acceptance condition.

use chrono::{DateTime, Utc};

use crate::business::store::history::{ParseMode, parse_task};
use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::TaskView;
use crate::business::store::reader;
use crate::business::store::{FileStore, TaskTextParts};
use crate::domain::{Actor, Changed, Draft, ProjectId};
use crate::error::CliError;

use crate::business::store::ops::{
    HistoryKind, Transition, lock_project, save_task_with_markdown, stamp, transition_event,
    write_parts,
};
use crate::business::tasks::view;

impl FileStore {
    /// Set the acceptance condition `condition` of a task to `done`, as a
    /// person or connected agent. The latest TASK.md is read under the project lock and only that
    /// condition changes, so the person's choice wins over any change made
    /// since they loaded the task, and nothing else is lost. A condition that
    /// already has the value changes nothing. An archived task is refused; a
    /// task in Done stays there. When every condition of an eligible AI task is
    /// checked, the watcher then moves it to Done as it does for an agent.
    pub fn set_acceptance_done(
        &self,
        project: &ProjectId,
        id: i64,
        condition: &str,
        done: bool,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.set_acceptance_done_inner(project, id, condition, done, now, false)
    }

    /// An agent checks a verified condition, subject to task and connection protections.
    pub fn check_acceptance_as_agent(
        &self,
        project: &ProjectId,
        id: i64,
        condition: &str,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.set_acceptance_done_inner(project, id, condition, true, now, true)
    }

    fn set_acceptance_done_inner(
        &self,
        project: &ProjectId,
        id: i64,
        condition: &str,
        done: bool,
        now: DateTime<Utc>,
        agent: bool,
    ) -> Result<Changed<TaskView>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        if agent {
            if task.draft == Some(Draft::Human) {
                return Err(CliError::TaskIsDraft { id });
            }
            crate::domain::ensure_ai_task_not_done(task.id, task.task_status, Actor::Ai)?;
            crate::business::store::ops::assignment::ensure_session_may_write(
                shared,
                &project_dir,
                &task,
            )?;
        }
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        let md_path = layout::task_md(&layout::task_dir(&project_dir, id));
        let label = layout::shared_label(shared, &md_path);
        let parsed = parse_task(&io::read_text(&md_path, &label)?, ParseMode::Stored);
        if let Some(defect) = parsed.acceptance_defects.first() {
            return Err(CliError::FileInvalid {
                file: label,
                field: defect.field.clone(),
                reason: defect.reason.clone(),
            });
        }
        let mut items = parsed.acceptance;
        let Some(item) = items.iter_mut().find(|item| item.id == condition) else {
            return Err(CliError::InvalidArgument {
                message: format!("Task #{id} has no acceptance condition {condition}."),
                command: None,
            });
        };
        if item.done == done {
            return Ok(Changed {
                value: view(shared, project, id)?,
                changed: false,
            });
        }
        item.done = done;
        let at = stamp(now);
        let language = self.history_language(project, &task)?;
        let (english, japanese) = if done {
            (
                format!("A person marked {condition} as met."),
                format!("ユーザーが{condition}を達成にしました。"),
            )
        } else {
            (
                format!("A person marked {condition} as not met."),
                format!("ユーザーが{condition}を未達成に戻しました。"),
            )
        };
        let (english, japanese) = if agent {
            (
                format!("An agent marked {condition} as met."),
                format!("エージェントが{condition}を達成にしました。"),
            )
        } else {
            (english, japanese)
        };
        let event = transition_event(Transition {
            kind: HistoryKind::Acceptance,
            language,
            reason: Some(language.text(&english, &japanese)),
            from_task: Some(task.task_status),
            to_task: task.task_status,
            from_agent: Some(task.agent_status),
            to_agent: task.agent_status,
            at,
        })?;
        task.history.push(event);
        let markdown = write_parts(
            shared,
            &project_dir,
            &mut task,
            TaskTextParts {
                acceptance: Some(&items),
                ..Default::default()
            },
        )?;
        task.updated_at = at;
        save_task_with_markdown(shared, &project_dir, &task, markdown.as_deref())?;
        Ok(Changed {
            value: view(shared, project, id)?,
            changed: true,
        })
    }
}
