//! The `board_projects` table: one row per project, holding what `project.json` used to.
//!
//! Every write bumps the project's board revision in the same transaction, so another process
//! that follows the database reloads the project. The table keeps project names unique, so a
//! creation or a rename needs no lock of its own.

use std::path::Path;

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use super::file_intents::bump_revision;
use super::layout;
use super::model::ProjectRecord;
use crate::clock::{format_utc, parse_utc};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::foundation::database::{self, sqlite_to_cli};

const COLUMNS: &str = "id, name, created_at, next_task_id, next_question_id, \
                       default_epics_seeded, release_version";

fn connection(shared: &Path) -> Result<Connection, CliError> {
    Ok(database::ready(&layout::database_file(shared))?)
}

/// The row of one project, or `None` when it has none.
pub(crate) fn read(shared: &Path, id: &ProjectId) -> Result<Option<ProjectRecord>, CliError> {
    let connection = connection(shared)?;
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM board_projects WHERE id = ?1"),
            [id.as_str()],
            record,
        )
        .optional()
        .map_err(sqlite_to_cli)?
        .transpose()
}

/// Every row, in no particular order.
pub(crate) fn all(shared: &Path) -> Result<Vec<ProjectRecord>, CliError> {
    let connection = connection(shared)?;
    let mut statement = connection
        .prepare(&format!("SELECT {COLUMNS} FROM board_projects"))
        .map_err(sqlite_to_cli)?;
    let rows = statement.query_map([], record).map_err(sqlite_to_cli)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(sqlite_to_cli)??);
    }
    Ok(out)
}

/// Add the row of a new project. A name another project has is `project_name_exists`.
pub(crate) fn insert(shared: &Path, project: &ProjectRecord) -> Result<(), CliError> {
    write(shared, project, |tx| {
        tx.execute(
            &format!("INSERT INTO board_projects ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"),
            params![
                project.id.as_str(),
                project.name,
                format_utc(project.created_at),
                project.next_task_id,
                project.next_question_id,
                project.default_epics_seeded,
                project.release_version,
            ],
        )
    })
}

/// Replace the row of a project. A name another project has is `project_name_exists`.
pub(crate) fn update(shared: &Path, project: &ProjectRecord) -> Result<(), CliError> {
    write(shared, project, |tx| {
        let changed = tx.execute(
            "UPDATE board_projects SET name = ?2, next_task_id = ?3, next_question_id = ?4,
                 default_epics_seeded = ?5, release_version = ?6
             WHERE id = ?1",
            params![
                project.id.as_str(),
                project.name,
                project.next_task_id,
                project.next_question_id,
                project.default_epics_seeded,
                project.release_version,
            ],
        )?;
        if changed == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(changed)
    })
}

/// Delete the row of a project. A project without a row is left as it is.
pub(crate) fn delete(shared: &Path, id: &ProjectId) -> Result<(), CliError> {
    database::write(&layout::database_file(shared), |tx| {
        tx.execute("DELETE FROM board_projects WHERE id = ?1", [id.as_str()])
            .map_err(sqlite_to_cli)?;
        super::records::delete_all(tx, id.as_str())?;
        bump_revision(tx, id.as_str()).map(drop)
    })
}

fn write(
    shared: &Path,
    project: &ProjectRecord,
    op: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<usize>,
) -> Result<(), CliError> {
    connection(shared)?;
    database::write(&layout::database_file(shared), |tx| {
        op(tx).map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => CliError::ProjectNotFound {
                project: project.id.to_string(),
            },
            error if is_unique_name(&error) => CliError::ProjectNameExists {
                name: project.name.clone(),
            },
            error => sqlite_to_cli(error),
        })?;
        bump_revision(tx, project.id.as_str()).map(drop)
    })
}

fn is_unique_name(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(failure, Some(message))
            if failure.code == ErrorCode::ConstraintViolation
                && message.contains("board_projects.name")
    )
}

fn record(row: &Row<'_>) -> rusqlite::Result<Result<ProjectRecord, CliError>> {
    let id: String = row.get(0)?;
    let created_at: String = row.get(2)?;
    let invalid = |field: &str, reason: &str| CliError::DatabaseError {
        reason: format!("board_projects row {id}: {field}: {reason}"),
    };
    let Ok(project_id) = id.parse::<ProjectId>() else {
        return Ok(Err(invalid("id", "not a project ID")));
    };
    let Ok(created_at) = parse_utc(&created_at) else {
        return Ok(Err(invalid("created_at", "not a UTC time")));
    };
    Ok(Ok(ProjectRecord {
        id: project_id,
        name: row.get(1)?,
        created_at,
        next_task_id: row.get(3)?,
        next_question_id: row.get(4)?,
        default_epics_seeded: row.get(5)?,
        release_version: row.get(6)?,
    }))
}

#[cfg(test)]
mod tests;
