//! Creating, reading and updating an epic.

use std::fs;

use chrono::{DateTime, Utc};

use crate::business::store::FileStore;
use crate::business::store::frontmatter;
use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::{EpicFile, EpicUpdate, EpicView, NewEpic};
use crate::business::store::reader;
use crate::business::store::records::{self, Kind};
use crate::business::store::validate::{self, EpicId};
use crate::domain::{Changed, Draft, ProjectId};
use crate::error::CliError;

use super::{
    document_to_store, epic_view, random_color, read_document, read_epic_file, save_epic,
    save_epic_and_document, view_of,
};
use crate::business::store::ops::{lock_project, stamp};

impl FileStore {
    /// Create an epic. The ID is folded to uppercase and checked, the color is
    /// stored as `#RRGGBB`, and the folder is built under a temporary name and
    /// renamed into place. An existing folder of that ID is `epic_id_taken`.
    pub fn create_epic(
        &self,
        project: &ProjectId,
        new: NewEpic,
        now: DateTime<Utc>,
    ) -> Result<EpicView, CliError> {
        let id = EpicId::normalize(&new.id)?;
        let name = validate::validate_epic_name(&new.name)?;
        let document = document_to_store(new.document)?;
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let color = match new.color.as_deref() {
            Some(text) => validate::normalize_color(text)?,
            None => {
                let used = reader::read_epics(shared, &project_dir).0;
                random_color(used.iter().map(|epic| epic.color.as_str()))?
            }
        };

        let target = layout::epic_dir(&project_dir, &id);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(CliError::EpicIdTaken { id: id.to_string() });
        }
        let label = layout::shared_label(shared, &target);
        let document_label = format!("{label}/EPIC.md");
        validate::ensure_document_body(&document, &document_label)?;

        let epics = layout::epics_dir(&project_dir);
        fs::create_dir_all(&epics).map_err(|e| io::write_error(&label, e))?;
        let temp = epics.join(format!(
            ".new-{}",
            io::random_hex(16).map_err(|e| io::write_error(&label, e))?
        ));
        let at = stamp(now);
        let file = EpicFile {
            format_version: layout::FORMAT_VERSION,
            id: id.clone(),
            name,
            color,
            draft: new.draft,
            attachments: Vec::new(),
            created_at: at,
            updated_at: at,
            // An epic the planning session of a request creates is that request's.
            plan_request_id: crate::business::store::ops::assignment::session_request_locked(
                shared,
                &project_dir,
            ),
        };
        let result = (|| -> Result<(), CliError> {
            fs::create_dir(&temp).map_err(|e| io::write_error(&label, e))?;
            io::write_atomic(
                &layout::epic_document(&temp),
                document.as_bytes(),
                &document_label,
            )?;
            // The record goes in before the folder appears, and out again if the folder does not.
            save_epic(&project_dir, &file)?;
            if let Err(error) = fs::rename(&temp, &target) {
                let _ = records::put(&project_dir, Kind::Epic, id.as_str(), None);
                return Err(io::write_error(&label, error));
            }
            io::sync_dir(&epics).map_err(|e| io::write_error(&label, e))
        })();
        if let Err(error) = result {
            let _ = fs::remove_dir_all(&temp);
            return Err(error);
        }
        epic_view(shared, project, &id)
    }

    /// Read one epic with its document.
    pub fn epic(&self, project: &ProjectId, id: &EpicId) -> Result<EpicView, CliError> {
        // The lock also finishes the one-time move to EPIC.md before the read.
        let (_dir, _lock) = lock_project(self.shared_dir(), project)?;
        epic_view(self.shared_dir(), project, id)
    }

    /// Change an epic's name, color, draft flag, and/or document. The document is
    /// checked before anything is written; EPIC.md is saved before epic.json.
    /// A value that does not change writes nothing.
    pub fn update_epic(
        &self,
        project: &ProjectId,
        id: &EpicId,
        update: EpicUpdate,
        now: DateTime<Utc>,
    ) -> Result<Changed<EpicView>, CliError> {
        let name = update
            .name
            .as_deref()
            .map(validate::validate_epic_name)
            .transpose()?;
        let color = update
            .color
            .as_deref()
            .map(validate::normalize_color)
            .transpose()?;
        let document = update
            .document
            .as_deref()
            .map(validate::normalize_document)
            .transpose()?;
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let (dir, mut file) = read_epic_file(shared, project, id)?;
        if update.refuse_if_draft && file.draft == Some(Draft::Human) {
            return Err(CliError::EpicIsDraft { id: id.to_string() });
        }

        let mut changed = false;
        // Turning the draft flag on or off alone does not move the update time.
        let mut content_changed = false;
        if let Some(name) = name
            && name != file.name
        {
            file.name = name;
            changed = true;
            content_changed = true;
        }
        if let Some(color) = color
            && color != file.color
        {
            file.color = color;
            changed = true;
            content_changed = true;
        }
        if let Some(draft) = update.draft
            && draft != file.draft
        {
            file.draft = draft;
            changed = true;
        }
        let current_document = read_document(shared, &dir)?;
        let next_document = document.unwrap_or_else(|| current_document.clone());
        let document_changed = next_document != current_document;
        if document_changed {
            let label = layout::shared_label(shared, &layout::epic_document(&dir));
            validate::ensure_document_body(&next_document, &label)?;
            changed = true;
            content_changed = true;
        }
        if changed {
            if content_changed {
                file.updated_at = stamp(now);
            }
            let document =
                document_changed.then_some((current_document.as_str(), next_document.as_str()));
            save_epic_and_document(&project_dir, &file, document)?;
        }
        Ok(Changed {
            value: view_of(file, next_document),
            changed,
        })
    }

    /// Replace an epic's task order, the `waves` list of its EPIC.md. The
    /// waves are checked first (positive
    /// IDs, no repeats across waves). IDs that no task of the epic holds any
    /// more are dropped, and so are the waves that become empty, so the stored
    /// order is the order of the tasks that exist. Other frontmatter keys and
    /// the body stay. A list that does not change writes nothing. With `refuse_if_draft`, a draft epic
    /// is refused with `epic_is_draft` before anything is written.
    pub fn set_epic_waves(
        &self,
        project: &ProjectId,
        id: &EpicId,
        waves: &[Vec<i64>],
        refuse_if_draft: bool,
        now: DateTime<Utc>,
    ) -> Result<Changed<EpicView>, CliError> {
        frontmatter::validate_waves(waves).map_err(|d| CliError::InvalidValue {
            field: d.field,
            reason: d.reason,
        })?;
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let (dir, mut file) = read_epic_file(shared, project, id)?;
        if refuse_if_draft && file.draft == Some(Draft::Human) {
            return Err(CliError::EpicIsDraft { id: id.to_string() });
        }
        let members: Vec<i64> = reader::read_snapshot_locked(shared, project)?
            .tasks
            .iter()
            .filter(|task| task.epic_id.as_deref() == Some(id.as_str()))
            .map(|task| task.id)
            .collect();
        let kept: Vec<Vec<i64>> = waves
            .iter()
            .map(|wave| {
                wave.iter()
                    .copied()
                    .filter(|task| members.contains(task))
                    .collect::<Vec<i64>>()
            })
            .filter(|wave| !wave.is_empty())
            .collect();

        let current_document = read_document(shared, &dir)?;
        let document_label = layout::shared_label(shared, &layout::epic_document(&dir));
        let next_document = frontmatter::compose_waves(&current_document, &kept).map_err(|d| {
            CliError::FileInvalid {
                file: document_label.clone(),
                field: d.field,
                reason: d.reason,
            }
        })?;
        let changed = next_document != current_document;
        if changed {
            validate::ensure_document_body(&next_document, &document_label)?;
            file.updated_at = stamp(now);
            save_epic_and_document(
                &project_dir,
                &file,
                Some((current_document.as_str(), next_document.as_str())),
            )?;
        }
        Ok(Changed {
            value: view_of(file, next_document),
            changed,
        })
    }
}
