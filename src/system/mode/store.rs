//! The row behind the modes: reading `modes` of `app_documents` and replacing it in one
//! transaction.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::foundation::database::{DatabaseError, documents};

const FORMAT_VERSION: u32 = 1;
const ROW: &str = "modes";

pub(super) fn read_projects(data_dir: &Path) -> Map<String, Value> {
    let Ok(Some(text)) = documents::read(&documents::database_in(data_dir), ROW) else {
        return Map::new();
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(mut row)) => match row.remove("projects") {
            Some(Value::Object(projects)) => projects,
            _ => Map::new(),
        },
        _ => Map::new(),
    }
}

/// The saved entries for `set`. A missing row is an empty map; any other parse error is
/// returned, so `set` never overwrites saved modes it could not read.
fn parse_strict(text: Option<String>) -> std::io::Result<Map<String, Value>> {
    let Some(text) = text else {
        return Ok(Map::new());
    };
    let invalid =
        |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, what.to_string());
    match serde_json::from_str::<Value>(&text).map_err(std::io::Error::other)? {
        Value::Object(mut row) => match row.remove("projects") {
            Some(Value::Object(projects)) => Ok(projects),
            None => Ok(Map::new()),
            Some(_) => Err(invalid("the saved modes: projects is not an object")),
        },
        _ => Err(invalid("the saved modes are not an object")),
    }
}

/// Read the row, let `change` edit the project's entry, and replace the row in one transaction.
/// An entry with neither a manual mode nor a window is removed.
pub(super) fn update(
    data_dir: &Path,
    project: &str,
    change: impl FnOnce(&mut Map<String, Value>),
) -> std::io::Result<()> {
    update_with(data_dir, project, |entry| {
        change(entry);
        Ok::<(), std::convert::Infallible>(())
    })
    .map(|_| ())
}

/// Why a change did not complete: the database failed, the saved row could not be read, or
/// `change` refused.
enum Failure<E> {
    Database(DatabaseError),
    Io(std::io::Error),
    Refused(E),
}

impl<E> From<DatabaseError> for Failure<E> {
    fn from(error: DatabaseError) -> Self {
        Self::Database(error)
    }
}

/// Like `update`, but `change` may refuse (nothing is saved).
pub(super) fn update_with<E>(
    data_dir: &Path,
    project: &str,
    change: impl FnOnce(&mut Map<String, Value>) -> Result<(), E>,
) -> std::io::Result<Result<(), E>> {
    let done = documents::update(&documents::database_in(data_dir), ROW, |text| {
        let mut projects = parse_strict(text).map_err(Failure::Io)?;
        let mut entry = projects
            .get(project)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        change(&mut entry).map_err(Failure::Refused)?;
        if entry.contains_key("kind") || entry.contains_key("schedule") {
            projects.insert(project.to_string(), Value::Object(entry));
        } else {
            projects.remove(project);
        }
        let text = serde_json::to_string_pretty(&json!({
            "formatVersion": FORMAT_VERSION,
            "projects": projects,
        }))
        .map_err(|error| Failure::Io(error.into()))?;
        Ok((Some(text), ()))
    });
    match done {
        Ok(()) => Ok(Ok(())),
        Err(Failure::Refused(error)) => Ok(Err(error)),
        Err(Failure::Io(error)) => Err(error),
        Err(Failure::Database(error)) => Err(std::io::Error::other(error)),
    }
}
