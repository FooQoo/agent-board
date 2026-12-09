//! Publishing and removing a whole task folder. Like the pair save, a folder is never seen half
//! written or half removed: it appears with one rename and leaves with one rename.

use std::fs;
use std::path::Path;

use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::{TaskFile, TaskMetadata};
use crate::error::CliError;

/// An image a new task is created with: its file name in `assets/` and its bytes.
pub(in crate::business) struct NewAsset<'a> {
    pub file_name: String,
    pub bytes: &'a [u8],
}

/// Publish a new task: `TASK.md` and any `assets` are written into `tasks/.new-<random>/`, the
/// task's record (with the digests of `markdown`) is added, and one rename makes the folder
/// `tasks/<id>/`. A task is listed by its folder, so it is never seen half created; a failure
/// removes the staging folder and the record. The caller holds the lock and has reserved the
/// number.
pub(in crate::business) fn create_task_folder(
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
        let mut doc = serde_json::to_vec_pretty(&metadata)
            .map_err(|e| io::write_error(&format!("{label}/task.json"), e))?;
        doc.push(b'\n');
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
        write_record(project_dir, task.id, Some(&doc))?;
        let placed = fs::rename(&staging, &target)
            .map_err(|e| io::write_error(&label, e))
            .and_then(|()| io::sync_dir(&tasks).map_err(|e| io::write_error(&label, e)));
        if placed.is_err() && !target.is_dir() {
            let _ = write_record(project_dir, task.id, None);
        }
        placed
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Write (or delete) the record of task `id` in one transaction that bumps the project's revision.
fn write_record(project_dir: &Path, id: i64, doc: Option<&[u8]>) -> Result<(), CliError> {
    use crate::business::store::records::{self, Record};
    let (shared, project) = records::locate(project_dir)
        .ok_or_else(|| io::write_error("tasks", "Not a project folder."))?;
    let record = Record::Task {
        project: project.to_string(),
        id,
    };
    crate::foundation::database::write(&layout::database_file(shared), |tx| {
        record.write(tx, doc)?;
        crate::business::store::file_intents::bump_revision(tx, project).map(drop)
    })
}

/// Remove the folder of task `id`. It is renamed to `tasks/.deleting-<random>` first, so a failure
/// while its files are removed leaves no half-deleted task behind; the caller holds the lock.
pub(in crate::business) fn delete_task_folder(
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
    write_record(project_dir, id, None)?;
    fs::remove_dir_all(&trash).map_err(|e| io::write_error(&label, e))
}
