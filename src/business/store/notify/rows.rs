//! The summaries and the IDs set aside, as rows of the database.
//!
//! A summary is one row of `board_summaries`, its JSON in `doc`, as one line of the old
//! `notify/YYYY-MM-DD.ldjson` held it. The IDs set aside are the project document `set_aside`.
//! Every write moves the project's summary revision (`<project>/notify` in `board_revisions`), not
//! the board's, so the server announces a change of the summaries without reloading the board.

use std::path::Path;

use rusqlite::{OptionalExtension, Transaction, params};

use crate::business::store::file_intents::bump_revision;
use crate::business::store::layout;
use crate::business::store::records;
use crate::error::CliError;
use crate::foundation::database::{self, sqlite_to_cli};

/// The key of a project's summary revision in `board_revisions`.
pub fn revision_key(project: &str) -> String {
    format!("{project}/notify")
}

/// Every stored summary of the project, as the JSON text of each.
pub(super) fn all(shared: &Path, project: &str) -> Result<Vec<String>, CliError> {
    let connection = records::connection(shared)?;
    let mut statement = connection
        .prepare("SELECT doc FROM board_summaries WHERE project_id = ?1 ORDER BY id")
        .map_err(sqlite_to_cli)?;
    statement
        .query_map([project], |row| row.get::<_, String>(0))
        .and_then(Iterator::collect)
        .map_err(sqlite_to_cli)
}

/// Run `change` in one write transaction that moves the project's summary revision when it
/// returns `true`.
pub(super) fn write<T>(
    shared: &Path,
    project: &str,
    change: impl FnOnce(&Transaction<'_>) -> Result<(T, bool), CliError>,
) -> Result<T, CliError> {
    database::write(&layout::database_file(shared), |tx| {
        let (value, changed) = change(tx)?;
        if changed {
            bump_revision(tx, &revision_key(project))?;
        }
        Ok(value)
    })
}

/// The JSON text of summary `id`, read in the transaction.
pub(super) fn read(
    tx: &Transaction<'_>,
    project: &str,
    id: &str,
) -> Result<Option<String>, CliError> {
    tx.query_row(
        "SELECT doc FROM board_summaries WHERE project_id = ?1 AND id = ?2",
        params![project, id],
        |row| row.get(0),
    )
    .optional()
    .map_err(sqlite_to_cli)
}

/// Store summary `id` as `doc`, replacing what it held.
pub(super) fn put(
    tx: &Transaction<'_>,
    project: &str,
    id: &str,
    doc: &str,
) -> Result<(), CliError> {
    tx.execute(
        "INSERT INTO board_summaries (project_id, id, doc) VALUES (?1, ?2, ?3)
         ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc",
        params![project, id, doc],
    )
    .map(drop)
    .map_err(sqlite_to_cli)
}
