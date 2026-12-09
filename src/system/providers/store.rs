//! Changing the registry for `agboard provider add` and `rm`. The registry is the `providers` row
//! of `app_documents` in `agboard.db`, edited as plain JSON, so an entry this version skips (or a
//! key it does not know) is kept as it was written; a row that is not a JSON array is never
//! overwritten.

use std::path::Path;

use crate::foundation::database::{DatabaseError, documents};

use serde_json::{Map, Value, json};

use super::ExternalProvider;
use super::parse::entry_of;

/// The JSON object of a provider, leaving out what is the default.
fn object_of(provider: &ExternalProvider) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), json!(provider.id));
    map.insert("label".into(), json!(provider.label));
    map.insert("command".into(), json!(provider.command));
    map.insert("args".into(), json!(provider.args));
    if !provider.env.is_empty() {
        map.insert("env".into(), json!(provider.env));
    }
    if let Some(resume) = provider.resume.as_str() {
        map.insert("resume".into(), json!(resume));
    }
    if !provider.planning {
        map.insert("planning".into(), json!(false));
    }
    if !provider.cwd_arg.is_empty() {
        map.insert("cwdArg".into(), json!(provider.cwd_arg));
    }
    Value::Object(map)
}

/// The entries of the registry as they are; an empty list when there is none.
fn read_array(path: &Path) -> Result<Vec<Value>, String> {
    let text = super::registry_text(path)
        .map_err(|error| format!("the provider registry cannot be read: {error}"))?;
    parse_array(text.as_deref())
}

fn parse_array(text: Option<&str>) -> Result<Vec<Value>, String> {
    match text {
        None => Ok(Vec::new()),
        Some(text) if text.trim().is_empty() => Ok(Vec::new()),
        Some(text) => match serde_json::from_str(text) {
            Ok(Value::Array(entries)) => Ok(entries),
            _ => Err("the provider registry is not a JSON array and is left as it is".to_string()),
        },
    }
}

fn id_of(entry: &Value) -> Option<&str> {
    entry.get("id").and_then(Value::as_str)
}

/// Add `provider`, or replace the entry with its id. The provider is checked as the reader
/// checks it, so what is saved is what will be used.
pub fn upsert(path: &Path, provider: &ExternalProvider) -> Result<(), String> {
    let object = object_of(provider);
    entry_of(&object, 1)
        .map_err(|why| why.replace("provider registry entry 1 was skipped: ", ""))?;
    change(path, |entries| {
        match entries.iter().position(|e| id_of(e) == Some(&provider.id)) {
            Some(index) => entries[index] = object,
            None => entries.push(object),
        }
        true
    })
}

/// Remove the entry with `id`; whether there was one.
pub fn remove(path: &Path, id: &str) -> Result<bool, String> {
    let mut removed = false;
    change(path, |entries| {
        let before = entries.len();
        entries.retain(|e| id_of(e) != Some(id));
        removed = entries.len() != before;
        removed
    })?;
    Ok(removed)
}

/// Why a change was not saved.
enum Failure {
    Database(DatabaseError),
    Refused(String),
}

impl From<DatabaseError> for Failure {
    fn from(error: DatabaseError) -> Self {
        Self::Database(error)
    }
}

/// Read the registry, let `edit` change its entries, and save them when `edit` returns
/// `true`, all in one transaction, so two changes at once never drop each other's entry and a
/// reader never sees half of a write. The database is private to the user: the registry may hold
/// the variables a provider needs.
fn change(path: &Path, edit: impl FnOnce(&mut Vec<Value>) -> bool) -> Result<(), String> {
    documents::update(&super::database_of(path), super::ROW, |text| {
        let mut entries = parse_array(text.as_deref()).map_err(Failure::Refused)?;
        if !edit(&mut entries) {
            return Ok((None, ()));
        }
        let mut text =
            serde_json::to_string_pretty(&entries).map_err(|e| Failure::Refused(e.to_string()))?;
        text.push('\n');
        Ok((Some(text), ()))
    })
    .map_err(|failure| match failure {
        Failure::Refused(reason) => reason,
        Failure::Database(error) => format!("the provider registry cannot be written: {error}"),
    })
}

/// The ids written in the registry, whether or not this version can read the entries.
pub fn ids_in(path: &Path) -> Vec<String> {
    read_array(path)
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| id_of(entry).map(str::to_owned))
        .collect()
}
