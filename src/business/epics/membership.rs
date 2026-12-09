//! Deleting an epic and setting the epic of a task.

use std::fs;

use chrono::{DateTime, Utc};

use crate::business::store::FileStore;
use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::{TaskFile, TaskView};
use crate::business::store::reader;
use crate::business::store::validate::EpicId;
use crate::domain::{Actor, Changed, ProjectId, is_open_ended_epic};
use crate::error::CliError;

use super::read_epic_file;
use crate::business::store::ops::{
    HistoryKind, Transition, lock_project, save_task_planning, stamp, transition_event,
};

/// Put `next` on the task as its epic and record the change, with the history language given:
/// shared by [`FileStore::set_task_epic`] and the one-save create and edit. The caller has checked
/// that the epic exists and that `next` differs from the task's epic.
pub(in crate::business) fn set_epic_in(
    task: &mut TaskFile,
    next: Option<String>,
    language: HistoryLanguage,
    now: DateTime<Utc>,
) -> Result<(), CliError> {
    let at = stamp(now);
    let english = format!(
        "Changed epic from {} to {}.",
        task.epic_id.as_deref().unwrap_or("none"),
        next.as_deref().unwrap_or("none")
    );
    let japanese = format!(
        "所属エピックを{}から{}に変更しました。",
        task.epic_id.as_deref().unwrap_or("なし"),
        next.as_deref().unwrap_or("なし")
    );
    let reason = language.text(&english, &japanese);
    let event = transition_event(Transition {
        language,
        kind: HistoryKind::Epic,
        reason: Some(reason),
        from_task: Some(task.task_status),
        to_task: task.task_status,
        from_agent: Some(task.agent_status),
        to_agent: task.agent_status,
        at,
    })?;
    task.history.push(event);
    task.epic_id = next;
    task.updated_at = at;
    Ok(())
}

impl FileStore {
    /// Delete an epic folder. Refused with `epic_open_ended` for the BUG and
    /// ENHANCEMENT epics, and with `epic_in_use` while any task, archived ones
    /// included, names the epic. The folder is renamed out of the way first,
    /// then removed. A folder whose `epic.json` is broken can still be deleted.
    pub fn delete_epic(&self, project: &ProjectId, id: &EpicId) -> Result<(), CliError> {
        if is_open_ended_epic(id.as_str()) {
            return Err(CliError::EpicOpenEnded { id: id.to_string() });
        }
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let dir = layout::epic_dir(&project_dir, id);
        if !dir.is_dir() {
            return Err(CliError::EpicNotFound { id: id.to_string() });
        }
        for task_id in reader::task_ids(&project_dir)? {
            let task = reader::read_task_strict(shared, project, task_id)?;
            if task.epic_id.as_deref() == Some(id.as_str()) {
                return Err(CliError::EpicInUse { id: id.to_string() });
            }
        }
        let epics = layout::epics_dir(&project_dir);
        let label = layout::shared_label(shared, &dir);
        let trash = epics.join(format!(
            ".deleting-{}",
            io::random_hex(16).map_err(|e| io::write_error(&label, e))?
        ));
        fs::rename(&dir, &trash).map_err(|e| io::write_error(&label, e))?;
        io::sync_dir(&epics).map_err(|e| io::write_error(&label, e))?;
        crate::business::store::records::put(
            &project_dir,
            crate::business::store::records::Kind::Epic,
            id.as_str(),
            None,
        )?;
        fs::remove_dir_all(&trash).map_err(|e| io::write_error(&label, e))
    }

    /// Set (`Some`) or clear (`None`) the epic of a task. Only a real change
    /// adds an epic history event and moves `updatedAt`. An AI cannot change an
    /// archived or draft task; a person can.
    pub fn set_task_epic(
        &self,
        project: &ProjectId,
        task_id: i64,
        epic: Option<&EpicId>,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, task_id)?;
        if matches!(actor, Actor::Ai) {
            if task.archived_at.is_some() {
                return Err(CliError::TaskArchived { id: task_id });
            }
            if task.draft == Some(crate::domain::Draft::Human) {
                return Err(CliError::TaskIsDraft { id: task_id });
            }
        }
        crate::domain::ensure_ai_task_not_done(task.id, task.task_status, actor)?;
        if let Some(id) = epic {
            read_epic_file(shared, project, id)?;
        }
        let next = epic.map(|id| id.to_string());
        if task.epic_id == next {
            return Ok(Changed {
                value: reader::read_task_locked(shared, project, task_id)?,
                changed: false,
            });
        }
        let language = self.history_language(project, &task)?;
        set_epic_in(&mut task, next, language, now)?;
        save_task_planning(shared, &project_dir, &task)?;
        Ok(Changed {
            value: reader::read_task_locked(shared, project, task_id)?,
            changed: true,
        })
    }
}
