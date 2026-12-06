//! Atomic creation for the simple-request API, including images.

use chrono::{DateTime, Utc};

use crate::business::store::FileStore;
use crate::business::store::model::SimpleRequestInput;
use crate::business::store::ops::save::{NewAsset, create_task_folder};
use crate::business::store::ops::{lane_end, lock_project, save_project, stamp};
use crate::business::store::{io, layout, model, reader, validate};
use crate::domain::{Attachment, Column, ProjectId, validate_attachment, validate_title};
use crate::error::CliError;

impl FileStore {
    /// Create a simple AI task and publish its complete directory with one
    /// same-filesystem rename. Each accepted submission creates a new task.
    pub fn create_simple_request(
        &self,
        project: &ProjectId,
        request: SimpleRequestInput,
        now: DateTime<Utc>,
    ) -> Result<model::TaskView, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let title = validate_title(&request.title)?;
        let body = request.body.replace("\r\n", "\n");
        let normalized_body = crate::domain::normalize_and_validate_description(
            &crate::business::store::frontmatter::parse(&body).body,
        )?;
        let epic = request
            .epic_id
            .as_deref()
            .map(str::parse::<validate::EpicId>)
            .transpose()?;
        if let Some(epic) = &epic {
            crate::business::epics::read_epic_file(shared, project, epic)?;
        }

        let mut attachments = Vec::with_capacity(request.images.len());
        let mut total_bytes = 0usize;
        let mut seen_ids = std::collections::HashSet::new();
        for image in &request.images {
            if !seen_ids.insert(&image.id) {
                return Err(CliError::InvalidValue {
                    field: "attachmentId".into(),
                    reason: "Attachment IDs must be unique.".into(),
                });
            }
            let media_type = validate_attachment(&image.id, &image.name, &image.bytes)?;
            total_bytes = total_bytes.saturating_add(image.bytes.len());
            if total_bytes > crate::domain::MAX_TASK_ATTACHMENT_BYTES {
                return Err(CliError::AttachmentLimitExceeded);
            }
            attachments.push((
                media_type.to_string(),
                image
                    .name
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(&image.name)
                    .to_string(),
            ));
        }
        if request.images.len() > crate::domain::MAX_TASK_ATTACHMENTS {
            return Err(CliError::AttachmentLimitExceeded);
        }

        let mut project_file = reader::read_project_file(shared, project)?;
        let id = project_file.next_task_id;
        project_file.next_task_id = id
            .checked_add(1)
            .ok_or_else(|| io::write_error("project.json", "The task number overflowed."))?;
        // Reserving before the staged write intentionally permits gaps after
        // failures and prevents reuse across concurrent requests.
        save_project(shared, &project_dir, &project_file)?;

        let at = stamp(now);
        let position = lane_end(shared, project, Column::Todo)?;
        let mut stored_attachments = Vec::with_capacity(request.images.len());
        for (image, (media_type, name)) in request.images.iter().zip(&attachments) {
            stored_attachments.push(Attachment {
                id: image.id.clone(),
                name: name.clone(),
                media_type: media_type.clone(),
                size: image.bytes.len() as i64,
                created_at: at,
            });
        }
        let language = self.explicit_language().unwrap_or_else(|| {
            crate::business::store::history_language::HistoryLanguage::infer(
                &normalized_body,
                &title,
            )
        });
        let agent_id = crate::business::store::ops::assignment::new_task_agent_id_locked(
            shared,
            &project_dir,
            language,
            now,
        )?;
        let task = model::TaskFile {
            epic_id: epic.map(|value| value.to_string()),
            attachments: stored_attachments,
            ..crate::business::tasks::new_task_file(crate::business::tasks::NewTaskFields {
                id,
                title,
                assignee: crate::domain::Assignee::Ai,
                lane: Column::Todo,
                position,
                at,
                agent_id,
                language,
            })?
        };
        // The heading follows the card's language, as its history does.
        let heading = language.text("Original request", "元の依頼");
        let full_body = format!("## {heading}\n\n{}", normalized_body.trim_end());
        // The card starts in Todo, so it needs what a send needs. A request carries no acceptance
        // conditions of its own, so it is refused until the planning gives it some.
        let full_body = super::ready::ready_text(id, &full_body, language)?.unwrap_or(full_body);
        let markdown =
            crate::business::tasks::new_task_markdown(shared, &project_dir, &task, &full_body)?;
        let mut assets = Vec::with_capacity(request.images.len());
        for (image, (media_type, _)) in request.images.iter().zip(&attachments) {
            let ext = layout::asset_extension(media_type)
                .ok_or_else(|| io::write_error("assets", "unsupported image type"))?;
            assets.push(NewAsset {
                file_name: format!("{}.{}", image.id, ext),
                bytes: &image.bytes,
            });
        }
        create_task_folder(shared, &project_dir, &task, &markdown, &assets)?;
        reader::read_task_locked(shared, project, id)
    }
}
