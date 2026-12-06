//! Saving a draft together with the images a person removed or added.

use chrono::{DateTime, Utc};

use crate::business::store::model::TaskView;
use crate::business::store::reader;
use crate::business::store::{DraftSave, FileStore};
use crate::domain::{AttachmentInput, Changed, ProjectId, validate_title};
use crate::error::CliError;

use super::normalize_description;
use crate::business::store::ops::attachment::staged::stage_images;
use crate::business::store::ops::lock_project;

/// The images a save removes and adds.
pub struct ImageChanges {
    pub removed: Vec<String>,
    pub added: Vec<AttachmentInput>,
}

impl FileStore {
    /// `edit_draft_task_to` plus image changes, all under one project lock. Every
    /// refusal and every check on the image change set is decided before the
    /// first write. New image files are written first, the image list and the
    /// text are committed in one task save, and removed files are deleted only
    /// after that save succeeds, so a failed save leaves the prior state intact.
    pub fn edit_draft_task_with_images(
        &self,
        project: &ProjectId,
        id: i64,
        text: (Option<&str>, Option<&str>),
        finalize: DraftSave,
        images: ImageChanges,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let title = text.0.map(validate_title).transpose()?;
        let description = text.1.map(normalize_description).transpose()?;
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        crate::business::store::ops::assignment::ensure_session_may_write(
            shared,
            &project_dir,
            &task,
        )?;
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        if task.draft.is_none() {
            return Err(CliError::TaskNotDraft { id });
        }
        let touched = !images.removed.is_empty() || !images.added.is_empty();
        let staged = stage_images(
            shared,
            &project_dir,
            &task,
            &images.removed,
            images.added,
            now,
        )?;
        let attachments = touched.then(|| staged.attachments.clone());
        // After the commit the new files stay, because the saved task lists them. On `Err`
        // they are taken back, unless the stored task lists them: an unresolved save
        // can still be committed by recovery.
        let saved = match self.save_draft_locked(
            &project_dir,
            project,
            id,
            (title, description),
            (finalize, attachments),
            now,
        ) {
            Ok(saved) => saved,
            Err(error) => {
                let stored = reader::read_task_strict(shared, project, id).ok();
                staged.discard_unlisted(stored.as_ref().map(|t| t.attachments.as_slice()));
                return Err(error);
            }
        };
        staged.finish();
        Ok(saved.into_changed(shared, &project_dir))
    }
}
