//! Saving several board changes as one: records in the database and documents on disk.
//!
//! A change names its target by a path relative to the project folder. A path that names a
//! record (`tasks/<id>/task.json`, see [`records`](super::records)) is written in the database; any
//! other path is a file (`TASK.md`, `EPIC.md`, `QA.md`, ...), recorded as a file write intent. Both
//! go into one `BEGIN IMMEDIATE` transaction that also bumps the project's revision. Its commit
//! is the commit point; the files are replaced after it, and a crash in between is rolled
//! forward by [`recover_locked`]. Each change's `old` bytes must still be what the record or the
//! file holds, so a direct edit is never overwritten. Callers hold the project's write lock. The
//! module never sends notifications.

mod batch;

pub use self::batch::*;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::file_intents::recover_intents;
use super::records;
use crate::error::CliError;
use crate::foundation::database;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PairTargets {
    pub metadata: PathBuf,
    pub markdown: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PairBytes {
    pub metadata: Vec<u8>,
    pub markdown: Vec<u8>,
}

/// Save a task's state and its `TASK.md` together. `old` must still be what they hold.
pub fn save_pair_locked(
    project: &Path,
    targets: &PairTargets,
    old: &PairBytes,
    new: &PairBytes,
) -> Result<(), CliError> {
    save_batch_locked(
        project,
        vec![
            FileChange {
                target: targets.metadata.clone(),
                old: Some(old.metadata.clone()),
                new: Some(new.metadata.clone()),
            },
            FileChange {
                target: targets.markdown.clone(),
                old: Some(old.markdown.clone()),
                new: Some(new.markdown.clone()),
            },
        ],
    )
}

/// Roll forward the file writes a crash left between a commit and the file replacement, before
/// anything is read. A file someone else changed in between stops the recovery with an error
/// that names it, and is never overwritten. Returns how many writes were resolved.
pub fn recover_locked(project: &Path) -> Result<usize, CliError> {
    let Some((shared, project_id)) = records::locate(project) else {
        return Ok(0);
    };
    let pending: bool = records::connection(shared)?
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM board_file_writes WHERE project_id = ?1)",
            [project_id],
            |row| row.get(0),
        )
        .map_err(database::sqlite_to_cli)?;
    if !pending {
        return Ok(0);
    }
    database::write(
        &crate::business::store::layout::database_file(shared),
        |tx| recover_intents(tx, shared, project_id),
    )
}
