//! The record that owns images, loaded and saved as one value.

use std::path::Path;

use crate::business::store::layout;
use crate::business::store::model::{AttachmentOwner, EpicFile, TaskFile};
use crate::business::store::reader;
use crate::domain::{Attachment, ProjectId};
use crate::error::CliError;

use super::super::save_task;
use crate::business::epics::{read_epic_file, save_epic};
use chrono::{DateTime, Utc};

/// The record that owns the images, read strictly.
pub(in crate::business) enum Loaded {
    Task(Box<TaskFile>),
    Epic(EpicFile),
}

impl Loaded {
    pub(in crate::business) fn attachments(&self) -> &[Attachment] {
        match self {
            Loaded::Task(task) => &task.attachments,
            Loaded::Epic(epic) => &epic.attachments,
        }
    }

    pub(in crate::business) fn attachments_mut(&mut self) -> &mut Vec<Attachment> {
        match self {
            Loaded::Task(task) => &mut task.attachments,
            Loaded::Epic(epic) => &mut epic.attachments,
        }
    }

    /// The version of the result that shows this image, when one does.
    pub(in crate::business) fn result_using(&self, attachment_id: &str) -> Option<u32> {
        match self {
            Loaded::Task(task) => task
                .results
                .iter()
                .find(|r| r.image_ids().contains(&attachment_id))
                .map(|r| r.version),
            Loaded::Epic(_) => None,
        }
    }

    pub(in crate::business) fn touch(&mut self, at: DateTime<Utc>) {
        match self {
            Loaded::Task(task) => task.updated_at = at,
            Loaded::Epic(epic) => epic.updated_at = at,
        }
    }

    /// A task that is archived takes no image changes for anyone. A draft
    /// takes none from the agent side (`block_drafts`); a person may change
    /// it. Epics have neither state.
    pub(in crate::business) fn ensure_writable(&self, block_drafts: bool) -> Result<(), CliError> {
        match self {
            Loaded::Task(task) if task.archived_at.is_some() => {
                Err(CliError::TaskArchived { id: task.id })
            }
            Loaded::Task(task) if block_drafts => {
                crate::domain::ensure_ai_task_not_done(
                    task.id,
                    task.task_status,
                    crate::domain::Actor::Ai,
                )?;
                if task.draft == Some(crate::domain::Draft::Human) {
                    Err(CliError::TaskIsDraft { id: task.id })
                } else {
                    Ok(())
                }
            }
            Loaded::Task(task)
                if block_drafts && task.draft == Some(crate::domain::Draft::Human) =>
            {
                Err(CliError::TaskIsDraft { id: task.id })
            }
            _ => Ok(()),
        }
    }

    /// A session may change a task's images only when the task is its agent's to change; a
    /// refusal comes before any image file is written.
    pub(in crate::business) fn ensure_session_may_write(
        &self,
        shared: &Path,
        project_dir: &Path,
    ) -> Result<(), CliError> {
        match self {
            Loaded::Task(task) => {
                super::super::assignment::ensure_session_may_write(shared, project_dir, task)
            }
            Loaded::Epic(_) => Ok(()),
        }
    }
}

pub(in crate::business) fn load(
    shared: &Path,
    project: &ProjectId,
    owner: &AttachmentOwner,
) -> Result<Loaded, CliError> {
    match owner {
        AttachmentOwner::Task(id) => Ok(Loaded::Task(Box::new(reader::read_task_strict(
            shared, project, *id,
        )?))),
        AttachmentOwner::Epic(id) => {
            read_epic_file(shared, project, id).map(|(_, file)| Loaded::Epic(file))
        }
    }
}

pub(in crate::business) fn save(
    shared: &Path,
    project_dir: &Path,
    loaded: &Loaded,
) -> Result<(), CliError> {
    match loaded {
        Loaded::Task(task) => save_task(shared, project_dir, task),
        Loaded::Epic(epic) => save_epic(shared, &layout::epic_dir(project_dir, &epic.id), epic),
    }
}
