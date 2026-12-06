//! Editing a person's draft: its title and body, its parts, and how the draft ends.

use std::path::Path;

use chrono::{DateTime, Utc};

use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::model::TaskView;
use crate::business::store::{DraftSave, FileStore, TaskTextParts};
use crate::domain::{Actor, Attachment, Changed, Draft, ProjectId, validate_title};
use crate::error::CliError;

use super::draft::draft_event;
use super::edit::{EditKind, EditTarget, EditText, TaskEdit, read_editable};
use super::saved::SavedDraft;
use super::{normalize_description, view};
use crate::business::store::ops::{
    lock_project, save_task_text, save_task_with_markdown, stamp, write_parts, write_text,
};

impl FileStore {
    /// Save the title and body of a draft, ending as the draft `finalize` says: `None` saves and
    /// keeps the draft, `Some(None)` finalizes it. `updatedAt` moves only when a text changes.
    pub fn edit_draft_task_to(
        &self,
        project: &ProjectId,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
        finalize: DraftSave,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let edit = TaskEdit {
            title,
            text: EditText::Whole(description),
            actor: Actor::Human,
            ..TaskEdit::default()
        };
        self.edit_task_with(project, id, edit, EditTarget::Draft(finalize), now)
    }

    pub(super) fn edit_draft_text(
        &self,
        project: &ProjectId,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
        finalize: DraftSave,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let title = title.map(validate_title).transpose()?;
        let description = description.map(normalize_description).transpose()?;
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        Ok(self
            .save_draft_locked(
                &project_dir,
                project,
                id,
                (title, description),
                (finalize, None),
                now,
            )?
            .into_changed(shared, &project_dir))
    }

    /// `edit_draft_task_to` for a caller that holds the project lock, with the
    /// title and description already validated; `images` replaces the image list.
    /// `Err` means nothing was committed; `Ok` holds the saved state.
    pub(super) fn save_draft_locked(
        &self,
        project_dir: &Path,
        project: &ProjectId,
        id: i64,
        (title, description): (Option<String>, Option<String>),
        (finalize, images): (DraftSave, Option<Vec<Attachment>>),
        now: DateTime<Utc>,
    ) -> Result<SavedDraft, CliError> {
        let shared = self.shared_dir();
        let mut task = read_editable(shared, project, id, EditKind::Draft)?;
        let owner = task.draft.ok_or(CliError::TaskNotDraft { id })?;
        let current = Some(owner);
        let target = resolve_finalize(finalize.target, owner);
        let (text_changed, markdown) =
            write_text(shared, project, project_dir, &mut task, title, description)?;
        self.record_replacement_plan(project, &mut task, markdown.as_deref(), now)?;
        if !text_changed && target == current && images.is_none() {
            return SavedDraft::unchanged(shared, project, task);
        }
        let at = stamp(now);
        if text_changed || images.is_some() {
            task.updated_at = at;
        }
        if let Some(attachments) = images {
            task.attachments = attachments;
        }
        if target != current {
            task.draft = target;
            task.history.push(draft_event(
                &task,
                target,
                false,
                at,
                match markdown.as_deref() {
                    Some(text) => self
                        .explicit_language()
                        .unwrap_or_else(|| HistoryLanguage::infer(text, &task.title)),
                    None => self.history_language(project, &task)?,
                },
            )?);
        }
        // The commit returns the text it wrote, so the response needs no later read.
        let description = save_task_text(shared, project_dir, &task, markdown.as_deref())?;
        Ok(SavedDraft::committed(task, description))
    }

    /// `edit_draft_task_to` for body and acceptance parts.
    pub fn edit_draft_task_parts_to(
        &self,
        project: &ProjectId,
        id: i64,
        title: Option<&str>,
        parts: TaskTextParts<'_>,
        finalize: DraftSave,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let edit = TaskEdit {
            title,
            text: EditText::Parts(parts),
            actor: Actor::Human,
            ..TaskEdit::default()
        };
        self.edit_task_with(project, id, edit, EditTarget::Draft(finalize), now)
    }

    pub(super) fn edit_draft_parts(
        &self,
        project: &ProjectId,
        id: i64,
        title: Option<&str>,
        parts: TaskTextParts<'_>,
        finalize: DraftSave,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let title = title.map(validate_title).transpose()?;
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = read_editable(shared, project, id, EditKind::Draft)?;
        let owner = task.draft.ok_or(CliError::TaskNotDraft { id })?;
        let current = Some(owner);
        let target = resolve_finalize(finalize.target, owner);
        let title_changed = title.as_ref().is_some_and(|value| *value != task.title);
        let markdown = write_parts(shared, &project_dir, &mut task, parts)?;
        let text_changed = title_changed || markdown.is_some();
        if !text_changed && target == current {
            return Ok(Changed {
                value: view(shared, project, id)?,
                changed: false,
            });
        }
        let at = stamp(now);
        if text_changed {
            task.updated_at = at;
        }
        if let Some(title) = title {
            task.title = title;
        }
        if target != current {
            task.draft = target;
            task.history.push(draft_event(
                &task,
                target,
                false,
                at,
                match markdown.as_deref() {
                    Some(text) => self
                        .explicit_language()
                        .unwrap_or_else(|| HistoryLanguage::infer(text, &task.title)),
                    None => self.history_language(project, &task)?,
                },
            )?);
        }
        save_task_with_markdown(shared, &project_dir, &task, markdown.as_deref())?;
        Ok(Changed {
            value: view(shared, project, id)?,
            changed: true,
        })
    }
}

/// The draft a saved edit leaves: the current one when `finalize` is `None`.
fn resolve_finalize(finalize: Option<Option<Draft>>, current: Draft) -> Option<Draft> {
    finalize.unwrap_or(Some(current))
}
