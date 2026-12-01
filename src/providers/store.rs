//! Changing `providers.json` for `agboard provider add` and `rm`. The file is edited as plain JSON,
//! so an entry this version skips (or a key it does not know) is kept as the user wrote it;
//! a file that is not a JSON array is never overwritten.

use std::io::Write;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::parse::entry_of;
use super::{ExternalProvider, FILE_NAME};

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

/// The entries of the file as they are; an empty list for a missing file.
fn read_array(path: &Path) -> Result<Vec<Value>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(Vec::new()),
        Ok(text) => match serde_json::from_str(&text) {
            Ok(Value::Array(entries)) => Ok(entries),
            _ => Err(format!(
                "{FILE_NAME} is not a JSON array; fix or remove it first"
            )),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("{FILE_NAME} cannot be read: {error}")),
    }
}

fn id_of(entry: &Value) -> Option<&str> {
    entry.get("id").and_then(Value::as_str)
}

/// Add `provider`, or replace the entry with its id. The provider is checked as the reader
/// checks it, so what is saved is what will be used.
pub fn upsert(path: &Path, provider: &ExternalProvider) -> Result<(), String> {
    let object = object_of(provider);
    entry_of(&object, 1).map_err(|why| why.replace("providers.json entry 1 was skipped: ", ""))?;
    let mut entries = read_array(path)?;
    match entries.iter().position(|e| id_of(e) == Some(&provider.id)) {
        Some(index) => entries[index] = object,
        None => entries.push(object),
    }
    write_atomic(path, &entries)
}

/// Remove the entry with `id`; whether there was one.
pub fn remove(path: &Path, id: &str) -> Result<bool, String> {
    let mut entries = read_array(path)?;
    let before = entries.len();
    entries.retain(|e| id_of(e) != Some(id));
    if entries.len() == before {
        return Ok(false);
    }
    write_atomic(path, &entries)?;
    Ok(true)
}

/// Write `entries` as the whole file: to a temporary file next to it, then renamed over it, so
/// a reader never sees half of a write. The file is private to the user: it may hold the
/// variables a provider needs.
pub fn write_atomic(path: &Path, entries: &[Value]) -> Result<(), String> {
    let dir = path
        .parent()
        .ok_or_else(|| format!("{FILE_NAME} has no folder"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{FILE_NAME} cannot be written: {e}"))?;
    let temp = dir.join(format!(".{FILE_NAME}.{}.tmp", std::process::id()));
    let mut text = serde_json::to_string_pretty(entries).map_err(|e| e.to_string())?;
    text.push('\n');
    let written = (|| -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    })();
    written.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("{FILE_NAME} cannot be written: {e}")
    })
}

/// The ids written in the file, whether or not this version can read the entries.
pub fn ids_in(path: &Path) -> Vec<String> {
    read_array(path)
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| id_of(entry).map(str::to_owned))
        .collect()
}
