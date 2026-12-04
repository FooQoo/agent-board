//! Publishing and removing a whole task folder. Like the pair save, a folder is never seen half
//! written or half removed: it appears with one rename and leaves with one rename.

use std::fs;
use std::path::Path;

use crate::error::CliError;
use crate::file_store::io;
use crate::file_store::layout;

/// Remove the folder of task `id`. It is renamed to `tasks/.deleting-<random>` first, so a failure
/// while its files are removed leaves no half-deleted task behind; the caller holds the lock.
pub(in crate::file_store::ops) fn delete_task_folder(
    shared: &Path,
    project_dir: &Path,
    id: i64,
) -> Result<(), CliError> {
    let folder = layout::task_dir(project_dir, id);
    if !folder.is_dir() {
        return Err(CliError::TaskNotFound { id });
    }
    let tasks = layout::tasks_dir(project_dir);
    let label = layout::shared_label(shared, &folder);
    let trash = tasks.join(format!(
        ".deleting-{}",
        io::random_hex(16).map_err(|e| io::write_error(&label, e))?
    ));
    fs::rename(&folder, &trash).map_err(|e| io::write_error(&label, e))?;
    io::sync_dir(&tasks).map_err(|e| io::write_error(&label, e))?;
    fs::remove_dir_all(&trash).map_err(|e| io::write_error(&label, e))
}
