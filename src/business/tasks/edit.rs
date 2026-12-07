//! Editing a task: the one edit of the board and the command line, and the edit of a card that is
//! not a draft. The edit of a draft is in `edit_draft`.

use std::path::Path;

use chrono::{DateTime, Utc};

use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::model::TaskView;
use crate::business::store::reader;
use crate::business::store::{DraftSave, FileStore, TaskTextParts};
use crate::domain::{Actor, Changed, Draft, ProjectId, validate_title};
use crate::error::CliError;

use super::{normalize_description, view};
use crate::business::epics::{read_epic_file, set_epic_in};
use crate::business::store::ops::{
    lock_project, save_task_planning, save_task_with_markdown, stamp, write_text,
};
use crate::business::store::validate::EpicId;
use crate::business::versions::VersionChoice;
use crate::business::versions::names::{apply_version_in, resolve};

impl FileStore {
    /// Change the title and/or the body of a task that is neither archived nor
    /// a person's draft. A Backlog plan can be edited. An unchanged value changes nothing and writes nothing.
    pub fn edit_task(
        &self,
        project: &ProjectId,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let edit = TaskEdit {
            title,
            text: EditText::Whole(description),
            ..TaskEdit::default()
        };
        self.edit_task_with(project, id, edit, EditTarget::Card, now)
    }

    /// Edit a task: the one edit of the board and the command line. `target` is the entrance's
    /// kind of edit: the board edits a person's draft and ends it as `DraftSave` says, the command
    /// line edits a card that is not one. One readability check serves both (`read_editable`).
    ///
    /// A card edit sets the title, the text, the epic, and the planned version in one save; every
    /// check runs before anything is written. The text of an archived or Done card cannot change,
    /// and an agent cannot change the epic of an archived or Done card. The planned version is the
    /// one field a Done or archived card still takes, so an edit that touches it with another field
    /// of such a card is refused as a whole. For an agent the new text is checked against the
    /// saved language. A draft edit changes the text and the draft only.
    pub fn edit_task_with(
        &self,
        project: &ProjectId,
        id: i64,
        edit: TaskEdit<'_>,
        target: EditTarget,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        match target {
            EditTarget::Draft(finalize) => {
                if edit.epic.is_some() || edit.plan.is_some() {
                    return Err(CliError::InvalidArgument {
                        message: "A draft's text is saved on its own; set its epic and version separately.".into(),
                        command: None,
                    });
                }
                match edit.text {
                    EditText::Whole(description) => {
                        self.edit_draft_text(project, id, edit.title, description, finalize, now)
                    }
                    EditText::Parts(parts) => {
                        self.edit_draft_parts(project, id, edit.title, parts, finalize, now)
                    }
                }
            }
            EditTarget::Card => self.edit_card(project, id, edit, now),
        }
    }

    fn edit_card(
        &self,
        project: &ProjectId,
        id: i64,
        edit: TaskEdit<'_>,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let EditText::Whole(description) = edit.text else {
            return Err(CliError::InvalidArgument {
                message: "A card's text is saved whole.".into(),
                command: None,
            });
        };
        let title = edit.title.map(validate_title).transpose()?;
        let description = description.map(normalize_description).transpose()?;
        let shared = self.shared_dir();
        if edit.actor == Actor::Ai
            && let Some(title) = &title
        {
            crate::content_language::ensure(shared, &[title])?;
        }
        let (project_dir, _lock) = lock_project(shared, project)?;
        let touches_text = title.is_some() || description.is_some();
        let mut task = if touches_text {
            let task = read_editable(shared, project, id, EditKind::Card)?;
            crate::domain::ensure_ai_task_not_done(task.id, task.task_status, edit.actor)?;
            task
        } else {
            reader::read_task_strict(shared, project, id)?
        };
        if edit.actor == Actor::Ai
            && let Some(text) = &description
        {
            let previous = reader::read_body(shared, project, id).ok();
            crate::content_language::ensure_document(shared, [text.as_str()], previous.as_deref())?;
        }
        if let Some(epic) = &edit.epic {
            if edit.actor == Actor::Ai {
                if task.archived_at.is_some() {
                    return Err(CliError::TaskArchived { id });
                }
                if task.draft == Some(Draft::Human) {
                    return Err(CliError::TaskIsDraft { id });
                }
            }
            crate::domain::ensure_ai_task_not_done(task.id, task.task_status, edit.actor)?;
            if let Some(epic) = epic {
                read_epic_file(shared, project, epic)?;
            }
        }
        let plan = match &edit.plan {
            Some(choice) => {
                if edit.actor == Actor::Ai && task.draft == Some(Draft::Human) {
                    return Err(CliError::TaskIsDraft { id });
                }
                Some(resolve(shared, project, choice)?)
            }
            None => None,
        };
        let (text_changed, markdown) = if touches_text {
            let written = write_text(shared, project, &project_dir, &mut task, title, description)?;
            self.record_replacement_plan(project, &mut task, written.1.as_deref(), now)?;
            written
        } else {
            (false, None)
        };
        if text_changed {
            task.updated_at = stamp(now);
        }
        let mut changed = text_changed;
        let next_epic = edit.epic.map(|epic| epic.map(|id| id.to_string()));
        if let Some(next) = next_epic
            && next != task.epic_id
        {
            let language = self.edit_language(project, &task, markdown.as_deref())?;
            set_epic_in(&mut task, next, language, now)?;
            changed = true;
        }
        if let Some(target) = plan
            && target != task.planned_version
        {
            let language = self.edit_language(project, &task, markdown.as_deref())?;
            apply_version_in(&mut task, target, language, now)?;
            changed = true;
        }
        if !changed {
            return Ok(Changed {
                value: view(shared, project, id)?,
                changed: false,
            });
        }
        if text_changed {
            save_task_with_markdown(shared, &project_dir, &task, markdown.as_deref())?;
        } else {
            // The epic and the version are planning, not the agent's work on the card.
            save_task_planning(shared, &project_dir, &task)?;
        }
        Ok(Changed {
            value: view(shared, project, id)?,
            changed: true,
        })
    }

    /// The history language of an edit: the saved one, or the one of the text being saved.
    fn edit_language(
        &self,
        project: &ProjectId,
        task: &crate::business::store::model::TaskFile,
        markdown: Option<&str>,
    ) -> Result<HistoryLanguage, CliError> {
        match markdown {
            Some(text) => Ok(self
                .explicit_language()
                .unwrap_or_else(|| HistoryLanguage::infer(text, &task.title))),
            None => self.history_language(project, task),
        }
    }
}

/// The kind of edit an entrance makes: the board edits a person's draft and ends it as
/// `DraftSave` says; the command line edits a card that is not a person's draft.
#[derive(Debug, Clone, Copy)]
pub enum EditTarget {
    Card,
    Draft(DraftSave),
}

/// The text an edit saves: the whole `TASK.md` text, or the body, conditions, and plans as parts
/// (a draft only).
#[derive(Debug, Clone, Copy)]
pub enum EditText<'a> {
    Whole(Option<&'a str>),
    Parts(TaskTextParts<'a>),
}

/// What an edit changes; a field left `None` stays as it is. `epic` is `Some(None)` to take the
/// task out of its epic. `actor` decides the rules an agent meets.
#[derive(Debug, Clone)]
pub struct TaskEdit<'a> {
    pub title: Option<&'a str>,
    pub text: EditText<'a>,
    pub epic: Option<Option<EpicId>>,
    pub plan: Option<VersionChoice>,
    pub actor: Actor,
}

impl Default for TaskEdit<'_> {
    fn default() -> Self {
        Self {
            title: None,
            text: EditText::Whole(None),
            epic: None,
            plan: None,
            actor: Actor::Ai,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditKind {
    Card,
    Draft,
}

/// The one check of whether a task's text can be edited, for both kinds of edit: an archived task
/// cannot; a card edit refuses a person's draft (`task_is_draft`), and a draft edit refuses a task
/// that is not a draft (`task_not_draft`).
pub(super) fn read_editable(
    shared: &Path,
    project: &ProjectId,
    id: i64,
    kind: EditKind,
) -> Result<crate::business::store::model::TaskFile, CliError> {
    let task = reader::read_task_strict(shared, project, id)?;
    if task.archived_at.is_some() {
        return Err(CliError::TaskArchived { id });
    }
    match kind {
        EditKind::Card if task.draft == Some(Draft::Human) => Err(CliError::TaskIsDraft { id }),
        EditKind::Draft if task.draft.is_none() => Err(CliError::TaskNotDraft { id }),
        _ => Ok(task),
    }
}
