//! The board records that live in the database, addressed by the path their file used to have.
//!
//! A task's state was `tasks/<id>/task.json`; it is now the `doc` of its row in `board_tasks`,
//! holding the same JSON. The save machinery and the readers still name a record by that path, so
//! a change of a record and a change of a file (`TASK.md`) travel together in one batch, and this
//! module decides which of the two a path is.

use std::path::{Component, Path};

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::layout;
use crate::error::CliError;
use crate::foundation::database::{self, sqlite_to_cli};

/// One record, named by its project and its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Record {
    /// The state of one task, formerly `tasks/<id>/task.json`.
    Task { project: String, id: i64 },
}

impl Record {
    /// The record a path relative to the project folder names, or `None` for a file.
    pub(crate) fn in_project(project: &str, relative: &Path) -> Option<Record> {
        let parts: Vec<&str> = relative
            .components()
            .map(|c| match c {
                Component::Normal(part) => part.to_str(),
                _ => None,
            })
            .collect::<Option<_>>()?;
        match parts.as_slice() {
            ["tasks", id, "task.json"] => Some(Record::Task {
                project: project.to_string(),
                id: task_number(id)?,
            }),
            _ => None,
        }
    }

    /// The record a path below the shared folder names (`projects/<id>/...`), or `None`.
    pub(crate) fn in_shared(relative: &Path) -> Option<Record> {
        let mut components = relative.components();
        let (Some(Component::Normal(projects)), Some(Component::Normal(project))) =
            (components.next(), components.next())
        else {
            return None;
        };
        if projects != "projects" {
            return None;
        }
        Record::in_project(project.to_str()?, components.as_path())
    }

    /// The record's bytes, or `None` when it does not exist.
    pub(crate) fn read(&self, connection: &Connection) -> Result<Option<Vec<u8>>, CliError> {
        match self {
            Record::Task { project, id } => connection
                .query_row(
                    "SELECT doc FROM board_tasks WHERE project_id = ?1 AND id = ?2",
                    params![project, id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map(|doc| doc.map(String::into_bytes))
                .map_err(sqlite_to_cli),
        }
    }

    /// Replace the record with `bytes`, or delete it.
    pub(crate) fn write(&self, tx: &Transaction<'_>, bytes: Option<&[u8]>) -> Result<(), CliError> {
        let text = bytes
            .map(|bytes| {
                std::str::from_utf8(bytes).map_err(|_| CliError::DatabaseError {
                    reason: format!("{}: the record is not UTF-8", self.label()),
                })
            })
            .transpose()?;
        let result = match (self, text) {
            (Record::Task { project, id }, Some(doc)) => tx.execute(
                "INSERT INTO board_tasks (project_id, id, doc) VALUES (?1, ?2, ?3)
                 ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc",
                params![project, id, doc],
            ),
            (Record::Task { project, id }, None) => tx.execute(
                "DELETE FROM board_tasks WHERE project_id = ?1 AND id = ?2",
                params![project, id],
            ),
        };
        result.map(drop).map_err(sqlite_to_cli)
    }

    /// The path the record is named by, relative to the shared folder.
    pub(crate) fn label(&self) -> String {
        match self {
            Record::Task { project, id } => format!("projects/{project}/tasks/{id}/task.json"),
        }
    }
}

fn task_number(text: &str) -> Option<i64> {
    if text.starts_with('0') || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>().ok().filter(|n| *n > 0)
}

/// A connection to the database of the data area whose shared folder is `shared`.
pub(crate) fn connection(shared: &Path) -> Result<Connection, CliError> {
    Ok(database::ready(&layout::database_file(shared))?)
}

/// The shared folder and the project ID of a project folder (`<shared>/projects/<id>`).
pub(crate) fn locate(project_dir: &Path) -> Option<(&Path, &str)> {
    let project = project_dir.file_name()?.to_str()?;
    let shared = project_dir.parent()?.parent()?;
    Some((shared, project))
}

/// The bytes of the record at `relative` in the project folder `project_dir`: `Ok(None)` when it
/// does not exist, and `None` (outer) when the path names a file, not a record.
pub(crate) fn read_in(
    project_dir: &Path,
    relative: &Path,
) -> Option<Result<Option<Vec<u8>>, CliError>> {
    let (shared, project) = locate(project_dir)?;
    let record = Record::in_project(project, relative)?;
    Some(connection(shared).and_then(|connection| record.read(&connection)))
}

/// The state of one task: what `task.json` held. `Ok(None)` when the task has no row.
pub(crate) fn task_doc(project_dir: &Path, id: i64) -> Result<Option<Vec<u8>>, CliError> {
    let relative = Path::new("tasks").join(id.to_string()).join("task.json");
    read_in(project_dir, &relative).unwrap_or(Ok(None))
}

/// The bytes at the absolute `path`: the record it names, or the file. `None` when neither
/// exists or it cannot be read.
pub(crate) fn read_any(path: &Path) -> Option<Vec<u8>> {
    for shared in path.ancestors().skip(3).take(4) {
        let Ok(relative) = path.strip_prefix(shared) else {
            continue;
        };
        if let Some(record) = Record::in_shared(relative) {
            return connection(shared)
                .and_then(|connection| record.read(&connection))
                .ok()
                .flatten();
        }
    }
    std::fs::read(path).ok()
}

/// [`task_doc`], with a missing row reported as an unreadable `label`, as a missing `task.json`
/// was.
pub(crate) fn task_bytes(project_dir: &Path, id: i64, label: &str) -> Result<Vec<u8>, CliError> {
    task_doc(project_dir, id)?
        .ok_or_else(|| super::io::read_error(label, "the task has no record in the database"))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod test_fs;
