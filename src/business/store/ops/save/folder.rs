//! Publishing and removing a whole task folder. Like the pair save, a folder is never seen half
//! written or half removed: it appears with one rename and leaves with one rename.

use std::fs;
use std::path::Path;

use crate::error::CliError;
use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::{TaskFile, TaskMetadata};

/// An image a new task is created with: its file name in `assets/` and its bytes.
pub(in crate::business::store::ops) struct NewAsset<'a> {
    pub file_name: String,
    pub bytes: &'a [u8],
}

/// Publish a new task folder: `task.json` (with the digests of `markdown`), `TASK.md`, and any
/// `assets` are written into `tasks/.new-<random>/`, which one rename makes `tasks/<id>/`. A
/// failure removes the staging folder, so the task is never seen half created. The caller holds
/// the lock and has reserved the number.
pub(in crate::business::store::ops) fn create_task_folder(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
    markdown: &str,
    assets: &[NewAsset<'_>],
) -> Result<(), CliError> {
    let tasks = layout::tasks_dir(project_dir);
    let target = layout::task_dir(project_dir, task.id);
    let label = layout::shared_label(shared, &target);
    if layout::has_symlink_below(project_dir, &target).map_err(|e| io::write_error(&label, e))? {
        return Err(io::write_error(&label, "a symbolic link is in the way"));
    }
    if target.exists() {
        return Err(io::write_error(&label, "the task folder already exists"));
    }
    let staging = tasks.join(format!(
        ".new-{}",
        io::random_hex(16).map_err(|e| io::write_error(&label, e))?
    ));
    fs::create_dir(&staging).map_err(|e| io::write_error(&label, e))?;
    let result = (|| -> Result<(), CliError> {
        let mut metadata = TaskMetadata::from(task);
        metadata.content_digest = Some(super::content_digest(markdown.as_bytes()));
        metadata.acceptance_digest = super::acceptance_digest(markdown.as_bytes());
        io::write_json(
            &layout::task_json(&staging),
            &metadata,
            &format!("{label}/task.json"),
        )?;
        io::write_atomic(
            &layout::task_md(&staging),
            markdown.as_bytes(),
            &format!("{label}/TASK.md"),
        )?;
        if !assets.is_empty() {
            let dir = layout::assets_dir(&staging);
            let assets_label = format!("{label}/assets");
            fs::create_dir(&dir).map_err(|e| io::write_error(&assets_label, e))?;
            for asset in assets {
                io::write_atomic(&dir.join(&asset.file_name), asset.bytes, &assets_label)?;
            }
        }
        fs::rename(&staging, &target).map_err(|e| io::write_error(&label, e))?;
        io::sync_dir(&tasks).map_err(|e| io::write_error(&label, e))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Remove the folder of task `id`. It is renamed to `tasks/.deleting-<random>` first, so a failure
/// while its files are removed leaves no half-deleted task behind; the caller holds the lock.
pub(in crate::business::store::ops) fn delete_task_folder(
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
