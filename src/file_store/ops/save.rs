//! Saving a task's `task.json` and `TASK.md` as one pair.

mod digest;
mod folder;

pub(super) use crate::file_store::transaction::{BatchFailure, FileChange};
pub(super) use digest::{acceptance_digest, content_digest};
pub(super) use folder::{NewAsset, create_task_folder, delete_task_folder};

use std::path::Path;

use crate::error::CliError;
use crate::file_store::frontmatter::{self};
use crate::file_store::history_language::HistoryLanguage;
use crate::file_store::io;
use crate::file_store::layout;
use crate::file_store::model::TaskFile;

pub(super) fn save_task(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
) -> Result<(), CliError> {
    save_task_with_markdown(shared, project_dir, task, None)
}

/// [`save_task`] for planning and bookkeeping that belongs to the project, not to the agent that
/// works the card: the session write guard does not apply.
pub(super) fn save_task_planning(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
) -> Result<(), CliError> {
    let _exempt = super::assignment::exempt();
    save_task(shared, project_dir, task)
}

pub(super) fn save_task_with_markdown(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
    replacement: Option<&str>,
) -> Result<(), CliError> {
    save_task_text(shared, project_dir, task, replacement).map(drop)
}

pub(super) fn save_task_expected(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
    expected_markdown: Option<&[u8]>,
) -> Result<(), CliError> {
    use crate::file_store::transaction::save_pair_locked;
    let (targets, old, new) = task_pair(shared, project_dir, task, None)?;
    if expected_markdown.is_some_and(|expected| expected != old.markdown) {
        return Err(CliError::TaskDocumentChanged { id: task.id });
    }
    save_pair_locked(project_dir, &targets, &old, &new)
}

pub(super) fn confirm_external_edit(
    shared: &Path,
    project_dir: &Path,
    project: &crate::domain::ProjectId,
    task: &TaskFile,
    expected_document_version: &str,
) -> Result<(), CliError> {
    use crate::file_store::transaction::save_pair_locked;
    let (targets, old, mut new) = task_pair(shared, project_dir, task, None)?;
    let current = crate::file_store::reader::read_task_locked(shared, project, task.id)?;
    if current.description.as_bytes() != old.markdown
        || crate::file_store::detail_version::task_versions(&current).document
            != expected_document_version
    {
        return Err(CliError::TaskDocumentChanged { id: task.id });
    }
    let mut metadata: crate::file_store::model::TaskMetadata =
        serde_json::from_slice(&new.metadata)
            .map_err(|error| io::write_error("task.json", error))?;
    metadata.external_edit = false;
    new.metadata = serde_json::to_vec_pretty(&metadata)
        .map_err(|error| io::write_error("task.json", error))?;
    new.metadata.push(b'\n');
    save_pair_locked(project_dir, &targets, &old, &new)
}

/// Like `save_task_with_markdown`, and returns the TASK.md text that was committed,
/// with `task.history` composed in, so a caller needs no read after the commit.
pub(super) fn save_task_text(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
    replacement: Option<&str>,
) -> Result<String, CliError> {
    use crate::file_store::transaction::save_pair_locked;
    let (targets, old, new) = task_pair(shared, project_dir, task, replacement)?;
    save_pair_locked(project_dir, &targets, &old, &new)?;
    Ok(String::from_utf8(new.markdown).expect("the composed TASK.md is UTF-8"))
}

/// Save `metadata` as the `task.json` of task `id` and leave `TASK.md` as it is, so its
/// modification time does not make an unchanged task look edited. The change goes through the
/// batch journal like any other, and is refused if `task.json` changed since it was read.
pub(super) fn save_task_metadata_only(
    shared: &Path,
    project_dir: &Path,
    id: i64,
    metadata: &crate::file_store::model::TaskMetadata,
) -> Result<(), CliError> {
    let path = layout::task_json(&layout::task_dir(project_dir, id));
    let label = layout::shared_label(shared, &path);
    let old = io::read_bytes(&path, &label)?;
    let mut json =
        serde_json::to_vec_pretty(metadata).map_err(|error| io::write_error(&label, error))?;
    json.push(b'\n');
    save_changes(
        project_dir,
        vec![FileChange {
            target: std::path::PathBuf::from(format!("tasks/{id}/task.json")),
            old: Some(old),
            new: Some(json),
        }],
    )
}

/// Save changes to message files and task pairs as one batch: every file or none. This is the
/// only way the operations reach the batch journal.
pub(super) fn save_changes(project_dir: &Path, changes: Vec<FileChange>) -> Result<(), CliError> {
    crate::file_store::transaction::save_batch_locked(project_dir, changes)
}

/// [`save_changes`], and whether a failure came after the commit point.
pub(super) fn save_changes_reporting(
    project_dir: &Path,
    changes: Vec<FileChange>,
) -> Result<(), BatchFailure> {
    crate::file_store::transaction::save_batch_reporting(project_dir, changes)
}

/// The two files of a task as one change of a batch.
pub(super) fn task_pair_changes(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
    replacement: Option<&str>,
) -> Result<Vec<FileChange>, CliError> {
    let (targets, old, new) = task_pair(shared, project_dir, task, replacement)?;
    Ok(vec![
        FileChange {
            target: targets.metadata,
            old: Some(old.metadata),
            new: Some(new.metadata),
        },
        FileChange {
            target: targets.markdown,
            old: Some(old.markdown),
            new: Some(new.markdown),
        },
    ])
}

/// The targets of a task's pair, their current bytes, and the bytes that hold `task`.
fn task_pair(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
    replacement: Option<&str>,
) -> Result<
    (
        crate::file_store::transaction::PairTargets,
        crate::file_store::transaction::PairBytes,
        crate::file_store::transaction::PairBytes,
    ),
    CliError,
> {
    use crate::file_store::history::{ParseMode, compose_task, parse_task};
    use crate::file_store::model::TaskMetadata;
    use crate::file_store::transaction::{PairBytes, PairTargets};

    let dir = layout::task_dir(project_dir, task.id);
    let json_path = layout::task_json(&dir);
    let md_path = layout::task_md(&dir);
    let json_label = layout::shared_label(shared, &json_path);
    let md_label = layout::shared_label(shared, &md_path);
    let old = PairBytes {
        metadata: io::read_bytes(&json_path, &json_label)?,
        markdown: io::read_bytes(&md_path, &md_label)?,
    };
    let text =
        std::str::from_utf8(&old.markdown).map_err(|_| crate::error::CliError::FileUnreadable {
            file: md_label.clone(),
            reason: "the file is not valid UTF-8".into(),
        })?;
    let old_meta: Option<crate::file_store::model::TaskMetadata> =
        serde_json::from_slice(&old.metadata).ok();
    super::assignment::check_session_write(shared, project_dir, old_meta.as_ref(), task)?;
    let parsed = parse_task(text, ParseMode::Stored);
    if let Some(defect) = parsed.history_defects.first() {
        return Err(CliError::FileInvalid {
            file: md_label,
            field: defect.field.clone(),
            reason: defect.reason.clone(),
        });
    }
    if task.history.len() < parsed.history.len()
        || task.history[..parsed.history.len()] != parsed.history
    {
        return Err(io::write_error(
            &json_label,
            "The task history changed before the operation could be saved.",
        ));
    }
    // A direct change to the conditions may arrive before the watcher.
    let direct_edit = old_meta.as_ref().is_some_and(|meta| {
        matches!(
            meta.task_status,
            crate::domain::Column::Doing | crate::domain::Column::Done
        ) && meta
            .content_digest
            .as_ref()
            .is_some_and(|digest| *digest != content_digest(&old.markdown))
            && meta.acceptance_digest.as_ref().is_some_and(|accepted| {
                acceptance_digest(&old.markdown).is_some_and(|current| current != *accepted)
            })
    });
    let mut history = task.history.clone();
    if direct_edit && !old_meta.as_ref().is_some_and(|m| m.external_edit) {
        // No request reaches this save, so the saved setting decides, then the card's text.
        let language = HistoryLanguage::saved(shared)
            .unwrap_or_else(|| HistoryLanguage::infer(text, &task.title));
        history.push(crate::file_store::model::HistoryRecord {
            at: crate::clock::now(),
            reason: language
                .text(
                    "The task file was updated directly; review is required.",
                    "タスクファイルが直接更新されました。確認が必要です。",
                )
                .into(),
            by: None,
        });
    }
    let markdown = if let Some(replacement) = replacement {
        let parts = frontmatter::parse(replacement);
        compose_task(replacement, &parts.body, None, &history)
            .map_err(|defect| CliError::FileInvalid {
                file: md_label.clone(),
                field: defect.field,
                reason: defect.reason,
            })?
            .into_bytes()
    } else if history == parsed.history {
        old.markdown.clone()
    } else {
        compose_task(text, &parsed.body, None, &history)
            .map_err(|defect| CliError::FileInvalid {
                file: md_label.clone(),
                field: defect.field,
                reason: defect.reason,
            })?
            .into_bytes()
    };
    let markdown = sync_planned_version(text, markdown, task, &md_label)?;
    let mut metadata = TaskMetadata::from(task);
    metadata.content_digest = Some(content_digest(&markdown));
    // Keep the last valid list if the current file has invalid acceptance frontmatter.
    metadata.acceptance_digest = acceptance_digest(&markdown).or_else(|| {
        old_meta
            .as_ref()
            .and_then(|meta| meta.acceptance_digest.clone())
    });
    metadata.external_edit =
        direct_edit || task.external_edit || old_meta.as_ref().is_some_and(|m| m.external_edit);
    let mut json = serde_json::to_vec_pretty(&metadata)
        .map_err(|error| io::write_error(&json_label, error))?;
    json.push(b'\n');
    Ok((
        PairTargets {
            metadata: std::path::PathBuf::from(format!("tasks/{}/task.json", task.id)),
            markdown: std::path::PathBuf::from(format!("tasks/{}/TASK.md", task.id)),
        },
        old,
        PairBytes {
            metadata: json,
            markdown,
        },
    ))
}

/// Make the `plannedVersion` of the composed TASK.md match `task`. The value the task was read
/// with is the one in the old text, so an operation that did not touch it changes nothing, a
/// `plannedVersion` that cannot be read is left as written, and an operation that set or cleared
/// it writes the key.
fn sync_planned_version(
    old_text: &str,
    markdown: Vec<u8>,
    task: &TaskFile,
    label: &str,
) -> Result<Vec<u8>, CliError> {
    let composed = String::from_utf8(markdown).expect("the composed TASK.md is UTF-8");
    let old = frontmatter::planned_version_of(old_text);
    let now = frontmatter::planned_version_of(&composed);
    let write = match (&old, &now) {
        // Unreadable before and not set by the operation: keep what the person wrote.
        (Err(_), _) => task.planned_version.is_some(),
        (Ok(before), _) if *before != task.planned_version => true,
        // A replacement text that dropped the key keeps the task's plan.
        (Ok(_), Ok(after)) => after.is_none() && task.planned_version.is_some(),
        (Ok(_), Err(_)) => false,
    };
    if !write {
        return Ok(composed.into_bytes());
    }
    frontmatter::compose_planned_version(&composed, task.planned_version.as_deref())
        .map(String::into_bytes)
        .map_err(|defect| CliError::FileInvalid {
            file: label.to_owned(),
            field: defect.field,
            reason: defect.reason,
        })
}
