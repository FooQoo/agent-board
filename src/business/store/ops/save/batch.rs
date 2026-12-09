//! Changes that commit as one batch: several records and files at once, or a task's state alone.

use std::path::{Path, PathBuf};

use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::TaskMetadata;
use crate::business::store::transaction::{BatchFailure, FileChange};
use crate::error::CliError;

/// Save `metadata` as the `task.json` of task `id` and leave `TASK.md` as it is, so its
/// modification time does not make an unchanged task look edited. The change is a batch like any
/// other, and is refused if the task's state changed since it was read.
pub(in crate::business) fn save_task_metadata_only(
    shared: &Path,
    project_dir: &Path,
    id: i64,
    metadata: &TaskMetadata,
) -> Result<(), CliError> {
    let path = layout::task_json(&layout::task_dir(project_dir, id));
    let label = layout::shared_label(shared, &path);
    let old = crate::business::store::records::task_bytes(project_dir, id, &label)?;
    let mut json =
        serde_json::to_vec_pretty(metadata).map_err(|error| io::write_error(&label, error))?;
    json.push(b'\n');
    save_changes(
        project_dir,
        vec![FileChange {
            target: PathBuf::from(format!("tasks/{id}/task.json")),
            old: Some(old),
            new: Some(json),
        }],
    )
}

/// Save changes to message files and task pairs as one batch: every change or none. This is the
/// only way the operations reach the batch.
pub(in crate::business) fn save_changes(
    project_dir: &Path,
    changes: Vec<FileChange>,
) -> Result<(), CliError> {
    crate::business::store::transaction::save_batch_locked(project_dir, changes)
}

/// [`save_changes`], and whether a failure came after the commit point.
pub(in crate::business) fn save_changes_reporting(
    project_dir: &Path,
    changes: Vec<FileChange>,
) -> Result<(), BatchFailure> {
    crate::business::store::transaction::save_batch_reporting(project_dir, changes)
}
