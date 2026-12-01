//! Reading `providers.json` tolerantly: whatever is wrong with the file or with one entry is
//! reported as a note and the rest is kept.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value};

use super::derive::{slug_of_command, title_of, unique_id};
use super::{ExternalProvider, RESERVED_IDS, ResumeMode, is_slug};

/// The keys an entry may have; any other key is ignored with a note.
const KNOWN_KEYS: [&str; 8] = [
    "id", "label", "command", "args", "env", "resume", "planning", "cwdArg",
];

/// What a read of the registry found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Loaded {
    pub providers: Vec<ExternalProvider>,
    /// One line for each problem that was skipped.
    pub notes: Vec<String>,
}

/// Read the registry at `path`. A missing file is an empty registry; the notes are also
/// written to the log, each distinct line once per process.
pub fn load_from(path: &Path) -> Loaded {
    let loaded = match std::fs::read_to_string(path) {
        Ok(text) => parse_entries(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Loaded::default(),
        Err(error) => Loaded {
            providers: Vec::new(),
            notes: vec![format!("providers.json cannot be read: {error}")],
        },
    };
    log_once(&loaded.notes);
    loaded
}

fn log_once(notes: &[String]) {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let mut seen = SEEN
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for note in notes {
        if seen.insert(note.clone()) {
            eprintln!("agboard: {note}");
        }
    }
}

/// Parse the text of a registry file.
pub fn parse_entries(text: &str) -> Loaded {
    let mut loaded = Loaded::default();
    let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(text) else {
        if !text.trim().is_empty() {
            loaded
                .notes
                .push("providers.json is not a JSON array and was ignored".into());
        }
        return loaded;
    };
    // An entry without an id takes one from its command, never one a written id names.
    let written: Vec<String> = entries
        .iter()
        .filter_map(|e| e.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    for (index, entry) in entries.iter().enumerate() {
        match entry_of(entry, index + 1) {
            Ok((mut provider, notes)) => {
                loaded.notes.extend(notes);
                if entry.get("id").is_none() {
                    let taken = |id: &str| {
                        written.iter().any(|w| w == id)
                            || loaded.providers.iter().any(|p| p.id == id)
                    };
                    provider.id = unique_id(&provider.id, taken);
                }
                if loaded.providers.iter().any(|p| p.id == provider.id) {
                    loaded.notes.push(format!(
                        "providers.json entry {}: the id \"{}\" is a duplicate and was skipped",
                        index + 1,
                        provider.id
                    ));
                } else {
                    loaded.providers.push(provider);
                }
            }
            Err(note) => loaded.notes.push(note),
        }
    }
    loaded
}

/// One entry, with the notes about keys it carries that are ignored.
pub(super) fn entry_of(
    entry: &Value,
    number: usize,
) -> Result<(ExternalProvider, Vec<String>), String> {
    let skip = |why: String| format!("providers.json entry {number} was skipped: {why}");
    let Value::Object(map) = entry else {
        return Err(skip("it is not an object".into()));
    };
    let command = string_key(map, "command")
        .filter(|c| !c.trim().is_empty())
        .ok_or_else(|| skip("it has no command".into()))?;
    let id = match map.get("id") {
        None => slug_of_command(&command),
        Some(Value::String(id)) if is_slug(id) && !RESERVED_IDS.contains(&id.as_str()) => {
            id.clone()
        }
        Some(Value::String(id)) if is_slug(id) => {
            return Err(skip(format!("\"{id}\" is reserved")));
        }
        Some(_) => return Err(skip("it has an id that is not a valid slug".into())),
    };
    let label = string_key(map, "label")
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty() && l.chars().count() <= 50 && !l.chars().any(char::is_control))
        .unwrap_or_else(|| title_of(&command));
    let args = strings(map.get("args")).ok_or_else(|| skip(format!("\"{id}\" has bad args")))?;
    let cwd_arg =
        strings(map.get("cwdArg")).ok_or_else(|| skip(format!("\"{id}\" has a bad cwdArg")))?;
    let env = env_of(map.get("env")).ok_or_else(|| skip(format!("\"{id}\" has a bad env")))?;
    let resume = match map.get("resume").and_then(Value::as_str) {
        None if !map.contains_key("resume") => ResumeMode::Advertised,
        Some("resume") => ResumeMode::Resume,
        Some("load") => ResumeMode::Load,
        Some("none") => ResumeMode::Never,
        _ => return Err(skip(format!("\"{id}\" has a bad resume"))),
    };
    let planning = match map.get("planning") {
        None => true,
        Some(Value::Bool(flag)) => *flag,
        Some(_) => return Err(skip(format!("\"{id}\" has a bad planning"))),
    };
    let notes = map
        .keys()
        .filter(|key| !KNOWN_KEYS.contains(&key.as_str()))
        .map(|key| format!("providers.json entry \"{id}\": the key \"{key}\" is ignored"))
        .collect();
    let provider = ExternalProvider {
        id,
        label,
        command,
        args,
        env,
        resume,
        planning,
        cwd_arg,
    };
    Ok((provider, notes))
}

fn string_key(map: &Map<String, Value>, key: &str) -> Option<String> {
    map.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// A missing key is an empty list; a value that is not a list of strings is `None`.
fn strings(value: Option<&Value>) -> Option<Vec<String>> {
    match value {
        None => Some(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect(),
        Some(_) => None,
    }
}

fn env_of(value: Option<&Value>) -> Option<BTreeMap<String, String>> {
    match value {
        None => Some(BTreeMap::new()),
        Some(Value::Object(map)) => map
            .iter()
            .map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
            .collect(),
        Some(_) => None,
    }
}
