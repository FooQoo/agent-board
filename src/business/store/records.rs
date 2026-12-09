//! The board records that live in the database, addressed by the path their file used to have.
//!
//! A task's state was `tasks/<id>/task.json`, and an epic's fields were `epics/<id>/epic.json`;
//! each is now the `doc` of its row in `board_tasks` or `board_epics`, holding the same JSON. The
//! save machinery and the readers still name a record by that path, so a change of a record and a
//! change of a file (`TASK.md`, `EPIC.md`) travel together in one batch, and this module decides
//! which of the two a path is.

use std::path::{Component, Path};

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::layout;
use crate::error::CliError;
use crate::foundation::database::{self, sqlite_to_cli};

mod kind;
use self::kind::DOCUMENTS;
use self::kind::message_number;
pub(crate) use self::kind::{KINDS, Kind};

/// One record, named by its kind, its project, and its ID.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Record {
    pub(crate) kind: Kind,
    pub(crate) project: String,
    key: Value,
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
        let joined = parts.join("/");
        if let Some((id, _)) = DOCUMENTS.iter().find(|(_, path)| *path == joined) {
            return Record::of(Kind::Document, project, id);
        }
        let [folder, name, file] = parts.as_slice() else {
            return None;
        };
        KINDS
            .into_iter()
            .find(|kind| kind.folder() == *folder && kind.file() == *file)
            .and_then(|kind| Record::of(kind, project, name))
    }

    /// The record of `kind` with the ID `name`, or `None` when the name is not a valid ID.
    pub(crate) fn of(kind: Kind, project: &str, name: &str) -> Option<Record> {
        Some(Record {
            kind,
            project: project.to_string(),
            key: kind.key(name)?,
        })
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
        let sql = format!(
            "SELECT doc FROM {} WHERE project_id = ?1 AND id = ?2",
            self.kind.table()
        );
        connection
            .query_row(&sql, params![self.project, self.key], |row| {
                row.get::<_, String>(0)
            })
            .optional()
            .map(|doc| doc.map(String::into_bytes))
            .map_err(sqlite_to_cli)
    }

    /// Replace the record with `bytes`, or delete it.
    pub(crate) fn write(&self, tx: &Transaction<'_>, bytes: Option<&[u8]>) -> Result<(), CliError> {
        let table = self.kind.table();
        let result = match bytes {
            Some(bytes) => {
                let doc = std::str::from_utf8(bytes).map_err(|_| CliError::DatabaseError {
                    reason: format!("{}: the record is not UTF-8", self.label()),
                })?;
                tx.execute(
                    &format!(
                        "INSERT INTO {table} (project_id, id, doc) VALUES (?1, ?2, ?3)
                         ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc"
                    ),
                    params![self.project, self.key, doc],
                )
            }
            None => tx.execute(
                &format!("DELETE FROM {table} WHERE project_id = ?1 AND id = ?2"),
                params![self.project, self.key],
            ),
        };
        result.map(drop).map_err(sqlite_to_cli)
    }

    /// The path the record is named by, relative to the shared folder.
    pub(crate) fn label(&self) -> String {
        let name = match &self.key {
            Value::Integer(n) => n.to_string(),
            Value::Text(text) => text.clone(),
            _ => String::new(),
        };
        if self.kind == Kind::Document {
            let path = DOCUMENTS
                .iter()
                .find(|(id, _)| *id == name)
                .map_or("", |(_, path)| path);
            return format!("projects/{}/{path}", self.project);
        }
        format!(
            "projects/{}/{}/{name}/{}",
            self.project,
            self.kind.folder(),
            self.kind.file()
        )
    }
}

/// The IDs of `kind` stored for the project of `project_dir`, in key order (messages by number).
pub(crate) fn ids(project_dir: &Path, kind: Kind) -> Result<Vec<String>, CliError> {
    let Some((shared, project)) = locate(project_dir) else {
        return Ok(Vec::new());
    };
    let connection = connection(shared)?;
    let mut statement = connection
        .prepare(&format!(
            "SELECT id FROM {} WHERE project_id = ?1",
            kind.table()
        ))
        .map_err(sqlite_to_cli)?;
    let mut ids: Vec<String> = statement
        .query_map([project], |row| row.get::<_, Value>(0))
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(sqlite_to_cli)?
        .into_iter()
        .filter_map(|value| match value {
            Value::Integer(n) => Some(n.to_string()),
            Value::Text(text) => Some(text),
            _ => None,
        })
        .collect();
    ids.sort_by_key(|id| (message_number(id).or_else(|| id.parse().ok()), id.clone()));
    Ok(ids)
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

/// The record of `kind` named `name` in the project folder `project_dir`, with its shared folder.
fn record_in<'a>(
    project_dir: &'a Path,
    kind: Kind,
    name: &str,
) -> Result<(&'a Path, Record), CliError> {
    let invalid = || super::io::read_error(kind.folder(), "Not a project folder or a valid ID.");
    let (shared, project) = locate(project_dir).ok_or_else(invalid)?;
    Ok((shared, Record::of(kind, project, name).ok_or_else(invalid)?))
}

/// The stored document of the record of `kind` named `name`; `Ok(None)` when it has no row.
pub(crate) fn doc(project_dir: &Path, kind: Kind, name: &str) -> Result<Option<Vec<u8>>, CliError> {
    let (shared, record) = record_in(project_dir, kind, name)?;
    record.read(&connection(shared)?)
}

/// Replace (`Some`) or delete (`None`) the record of `kind` named `name`, and move the project's
/// revision, in one write transaction.
pub(crate) fn put(
    project_dir: &Path,
    kind: Kind,
    name: &str,
    bytes: Option<&[u8]>,
) -> Result<(), CliError> {
    let (shared, record) = record_in(project_dir, kind, name)?;
    database::write(&layout::database_file(shared), |tx| {
        record.write(tx, bytes)?;
        super::file_intents::bump_revision(tx, &record.project).map(drop)
    })
}

/// Delete every record of `project` as it is deleted.
pub(crate) fn delete_all(tx: &Transaction<'_>, project: &str) -> Result<(), CliError> {
    delete_kinds(tx, project, &KINDS)
}

/// Delete the board of `project` (its tasks, epics, and messages) as it is emptied; its agents
/// and connections stay.
pub(crate) fn delete_board(tx: &Transaction<'_>, project: &str) -> Result<(), CliError> {
    delete_kinds(tx, project, &[Kind::Task, Kind::Epic, Kind::Message])
}

fn delete_kinds(tx: &Transaction<'_>, project: &str, kinds: &[Kind]) -> Result<(), CliError> {
    for kind in kinds {
        tx.execute(
            &format!("DELETE FROM {} WHERE project_id = ?1", kind.table()),
            [project],
        )
        .map_err(sqlite_to_cli)?;
    }
    Ok(())
}

/// The state of one task: what `task.json` held. `Ok(None)` when the task has no row.
pub(crate) fn task_doc(project_dir: &Path, id: i64) -> Result<Option<Vec<u8>>, CliError> {
    doc(project_dir, Kind::Task, &id.to_string())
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

/// The record of `kind` named `name`, with a missing row reported as an unreadable `label`, as a
/// missing file was.
pub(crate) fn bytes_of(
    project_dir: &Path,
    kind: Kind,
    name: &str,
    label: &str,
) -> Result<Vec<u8>, CliError> {
    doc(project_dir, kind, name)?
        .ok_or_else(|| super::io::read_error(label, "the record is missing from the database"))
}

/// [`bytes_of`] for the state of task `id`.
pub(crate) fn task_bytes(project_dir: &Path, id: i64, label: &str) -> Result<Vec<u8>, CliError> {
    bytes_of(project_dir, Kind::Task, &id.to_string(), label)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod test_fs;
