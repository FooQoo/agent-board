//! File write intents: how a board save that also changes a document (`TASK.md`, `EPIC.md`)
//! keeps the database and the file in step.
//!
//! The database transaction is the commit point. Inside it, the save records an intent holding
//! the new bytes ([`record_intent`]) and bumps the project's revision ([`bump_revision`]). After
//! the commit the file is replaced atomically and the intent is deleted ([`apply_intent`]). A
//! crash in between leaves the intent behind: [`recover_intents`] rolls it forward, and a reader
//! that sees one uses its bytes as the file's content ([`pending_bytes`]).
//!
//! Paths are relative to the data area's `shared/` folder, with `/` separators, and never leave
//! it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::io::{read_error, sync_dir, write_atomic, write_error};
use super::ops::save::content_digest;
use crate::clock;
use crate::error::CliError;
use crate::foundation::database::sqlite_to_cli;

/// What an intent does to its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change<'a> {
    /// Replace the file with these bytes, creating it when it is missing.
    Write(&'a [u8]),
    /// Delete the file.
    Delete,
}

/// One pending row of `board_file_writes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub id: i64,
    pub project_id: String,
    pub path: String,
    /// The digest the file has before the write; `None` when it must not exist.
    pub old_digest: Option<String>,
    pub new_digest: Option<String>,
    /// The new content; `None` for a delete.
    pub new_bytes: Option<Vec<u8>>,
}

/// Check that `path` stays inside the shared folder: relative, `/`-separated, and without an
/// empty, `.` or `..` part.
pub fn validate_path(path: &str) -> Result<(), CliError> {
    let valid = !path.is_empty()
        && !path.contains(['\\', '\0', ':'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
    if valid {
        Ok(())
    } else {
        Err(write_error(
            path,
            "the path must be relative and stay inside the shared folder",
        ))
    }
}

fn target(shared_root: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(shared_root.to_path_buf(), |acc, part| acc.join(part))
}

/// Record the intent to change `path`, inside the transaction the caller holds. `old_digest` is
/// the hex SHA-256 of the bytes expected on disk now (`None`: the file must not exist).
pub fn record_intent(
    tx: &Transaction<'_>,
    project_id: &str,
    path: &str,
    old_digest: Option<&str>,
    change: Change<'_>,
) -> Result<Intent, CliError> {
    validate_path(path)?;
    let pending: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM board_file_writes WHERE path = ?1)",
            [path],
            |row| row.get(0),
        )
        .map_err(sqlite_to_cli)?;
    if pending {
        return Err(write_error(path, "an earlier write to the file is pending"));
    }
    let (new_digest, new_bytes) = match change {
        Change::Write(bytes) => (Some(content_digest(bytes)), Some(bytes.to_vec())),
        Change::Delete => (None, None),
    };
    tx.execute(
        "INSERT INTO board_file_writes
             (project_id, path, old_digest, new_digest, new_bytes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            project_id,
            path,
            old_digest,
            new_digest,
            new_bytes,
            clock::format_utc(clock::now()),
        ],
    )
    .map_err(sqlite_to_cli)?;
    Ok(Intent {
        id: tx.last_insert_rowid(),
        project_id: project_id.to_string(),
        path: path.to_string(),
        old_digest: old_digest.map(str::to_string),
        new_digest,
        new_bytes,
    })
}

/// Add one to the project's board revision and return it. Every board write transaction does
/// this.
pub fn bump_revision(tx: &Transaction<'_>, project_id: &str) -> Result<i64, CliError> {
    tx.query_row(
        "INSERT INTO board_revisions (project_id, revision) VALUES (?1, 1)
         ON CONFLICT (project_id) DO UPDATE SET revision = revision + 1
         RETURNING revision",
        [project_id],
        |row| row.get(0),
    )
    .map_err(sqlite_to_cli)
}

/// Replace (or delete) the intent's file and then delete the intent row. Call it after the
/// transaction that recorded the intent has committed.
pub fn apply_intent(
    connection: &Connection,
    shared_root: &Path,
    intent: &Intent,
) -> Result<(), CliError> {
    apply_file(shared_root, intent)?;
    connection
        .execute("DELETE FROM board_file_writes WHERE id = ?1", [intent.id])
        .map_err(sqlite_to_cli)?;
    Ok(())
}

fn apply_file(shared_root: &Path, intent: &Intent) -> Result<(), CliError> {
    validate_path(&intent.path)?;
    let file = target(shared_root, &intent.path);
    let label = intent.path.as_str();
    match &intent.new_bytes {
        Some(bytes) => {
            if let Some(dir) = file.parent() {
                fs::create_dir_all(dir).map_err(|e| write_error(label, e))?;
            }
            write_atomic(&file, bytes, label)
        }
        None => {
            match fs::remove_file(&file) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(write_error(label, error)),
            }
            match file.parent() {
                Some(dir) => sync_dir(dir).map_err(|e| write_error(label, e)),
                None => Ok(()),
            }
        }
    }
}

fn digest_on_disk(shared_root: &Path, path: &str) -> Result<Option<String>, CliError> {
    match fs::read(target(shared_root, path)) {
        Ok(bytes) => Ok(Some(content_digest(&bytes))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(read_error(path, error)),
    }
}

fn pending(tx: &Connection, project_id: &str) -> Result<Vec<Intent>, CliError> {
    let mut statement = tx
        .prepare(
            "SELECT id, project_id, path, old_digest, new_digest, new_bytes
             FROM board_file_writes WHERE project_id = ?1 ORDER BY id",
        )
        .map_err(sqlite_to_cli)?;
    let rows = statement
        .query_map([project_id], |row| {
            Ok(Intent {
                id: row.get(0)?,
                project_id: row.get(1)?,
                path: row.get(2)?,
                old_digest: row.get(3)?,
                new_digest: row.get(4)?,
                new_bytes: row.get(5)?,
            })
        })
        .map_err(sqlite_to_cli)?;
    rows.collect::<rusqlite::Result<_>>().map_err(sqlite_to_cli)
}

/// Resolve every pending intent of the project, inside a write transaction. Returns how many
/// were resolved.
///
/// - The file already has the new content (or is already gone, for a delete): the row is deleted.
/// - The file still has the old content (or is missing, when the old digest is `None`): the
///   change is applied and the row is deleted.
/// - Anyone else changed the file: the row is kept and the error names the path, so a direct
///   edit is never overwritten.
pub fn recover_intents(
    tx: &Transaction<'_>,
    shared_root: &Path,
    project_id: &str,
) -> Result<usize, CliError> {
    let mut resolved = 0;
    for intent in pending(tx, project_id)? {
        let on_disk = digest_on_disk(shared_root, &intent.path)?;
        if on_disk != intent.new_digest {
            if on_disk != intent.old_digest {
                return Err(write_error(
                    &intent.path,
                    "the file has unexpected content; direct edits are not overwritten",
                ));
            }
            apply_file(shared_root, &intent)?;
        }
        tx.execute("DELETE FROM board_file_writes WHERE id = ?1", [intent.id])
            .map_err(sqlite_to_cli)?;
        resolved += 1;
    }
    Ok(resolved)
}

/// The bytes a pending intent holds for `path`, which a reader uses as the file's content.
/// `None` when no intent is pending; `Some(None)` when the pending intent deletes the file.
pub fn pending_bytes(
    connection: &Connection,
    path: &str,
) -> Result<Option<Option<Vec<u8>>>, CliError> {
    connection
        .query_row(
            "SELECT new_bytes FROM board_file_writes WHERE path = ?1",
            [path],
            |row| row.get(0),
        )
        .optional()
        .map_err(sqlite_to_cli)
}

#[cfg(test)]
mod tests;
