//! The card view: a card as the board shows it, the stored card with the run state the board
//! derives from its runs put on it.
//!
//! `file_store` reads the cards as their files hold them and never opens the board's database.
//! Every reader that shows a card or acts on its run state (the server, `agboard ls` and
//! `show`, the hook, the progress table, the scheduler) reads it here.

use std::path::Path;

use super::overlay_tasks;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::model::TaskView;
use crate::file_store::reader::{AllSnapshots, ProjectSnapshot};

/// One card, read strictly, with its run state.
pub fn task(files: &FileStore, project: &ProjectId, id: i64) -> Result<TaskView, CliError> {
    let mut task = files.task(project, id)?;
    put_on_task(files.shared_dir(), project, &mut task);
    Ok(task)
}

/// One project's unarchived cards with their run states, with its version, its cursor, and the
/// defects of its files.
pub fn board(files: &FileStore, project: &ProjectId) -> Result<ProjectSnapshot, CliError> {
    let mut snapshot = files.board(project)?;
    overlay_tasks(files.shared_dir(), project, &mut snapshot.tasks);
    Ok(snapshot)
}

/// [`board`] made from a read of the project already in memory (the server's index), so the
/// files are not read again.
pub fn board_of(files: &FileStore, read: &ProjectSnapshot) -> ProjectSnapshot {
    let mut snapshot = files.board_of(read);
    let id = snapshot.project.id.clone();
    overlay_tasks(files.shared_dir(), &id, &mut snapshot.tasks);
    snapshot
}

/// Every project's unarchived cards with their run states, in name order, with the catalog
/// version.
pub fn all_boards(files: &FileStore) -> Result<AllSnapshots, CliError> {
    let mut all = files.all_snapshots()?;
    for snapshot in &mut all.projects {
        let id = snapshot.project.id.clone();
        overlay_tasks(files.shared_dir(), &id, &mut snapshot.tasks);
    }
    Ok(all)
}

/// Put the run state on one card the caller has read from its files.
pub fn put_on_task(shared: &Path, project: &ProjectId, task: &mut TaskView) {
    overlay_tasks(shared, project, std::slice::from_mut(task));
}
