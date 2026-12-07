//! The new tasks that could not be loaded, handed to an approved orchestrator chat by its next
//! hook. A task placed in the project's folder by hand or by another program shows on the board
//! only once it loads; this tells the chat which ones did not and why. Each reason is shown once
//! to a connection: what a connection was told is kept in a small file under the data area,
//! named after the connection.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::business::store::reader::TaskLoadError;

/// How long a task folder must be left alone before its defect is reported: a program writing
/// the two files one after the other leaves the first alone for a moment.
pub(super) const SETTLE: Duration = Duration::from_secs(3);

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Sent {
    #[serde(default)]
    keys: Vec<String>,
}

/// The key of one report: the task folder and every cause, so a new cause is a new report.
fn key_of(error: &TaskLoadError) -> String {
    let mut key = error.path.clone();
    for cause in &error.causes {
        key.push('\n');
        key.push_str(&format!("{}|{}|{}", cause.file, cause.field, cause.reason));
    }
    key
}

fn path_of(data_dir: &Path, connection: &str) -> PathBuf {
    let name: String = connection
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    data_dir
        .join("hook-load-errors")
        .join(format!("{name}.json"))
}

fn load(path: &Path) -> Sent {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(path: &Path, sent: &Sent) {
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(text) = serde_json::to_vec(sent) else {
        return;
    };
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// The `AGBOARD_TASK_LOAD_ERRORS` context for the orchestrator `connection`, or `None` when it
/// has been told every current defect already. A defect of a folder changed in the last
/// [`SETTLE`] waits for a later hook. A defect that went away is forgotten, so it is reported
/// again if it comes back.
pub(super) fn notice(
    data_dir: &Path,
    connection: &str,
    errors: &[TaskLoadError],
    now: SystemTime,
) -> Option<String> {
    let path = path_of(data_dir, connection);
    let before = load(&path);
    let current: BTreeSet<String> = errors.iter().map(key_of).collect();
    let mut keys: Vec<String> = before
        .keys
        .iter()
        .filter(|key| current.contains(*key))
        .cloned()
        .collect();
    let settled = |error: &TaskLoadError| {
        error
            .modified_at
            .is_none_or(|at| now.duration_since(at).is_ok_and(|age| age >= SETTLE))
    };
    let fresh: Vec<&TaskLoadError> = errors
        .iter()
        .filter(|error| settled(error) && !keys.contains(&key_of(error)))
        .collect();
    let changed = keys.len() != before.keys.len() || !fresh.is_empty();
    keys.extend(fresh.iter().map(|error| key_of(error)));
    if changed {
        save(&path, &Sent { keys });
    }
    if fresh.is_empty() {
        return None;
    }
    let tasks: Vec<serde_json::Value> = fresh
        .iter()
        .map(|error| {
            serde_json::json!({
                "taskId": error.task_id,
                "path": error.path,
                "causes": error.causes.iter().map(|cause| serde_json::json!({
                    "file": cause.file,
                    "field": cause.field,
                    "reason": cause.reason,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let body = serde_json::json!({
        "tasks": tasks,
        "instruction": "These task folders were added to the project but could not be loaded, \
            so they are not on the board. Fix the files named in each cause; a new task is \
            registered once it loads with at least one valid acceptance condition.",
    });
    Some(format!("AGBOARD_TASK_LOAD_ERRORS\n{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::store::model::Problem;

    fn error(id: i64, reason: &str, modified_at: Option<SystemTime>) -> TaskLoadError {
        TaskLoadError {
            task_id: id,
            path: format!("tasks/{id}"),
            causes: vec![Problem {
                file: format!("tasks/{id}/TASK.md"),
                field: "acceptance".into(),
                reason: reason.into(),
            }],
            modified_at,
        }
    }

    #[test]
    fn each_defect_is_reported_once_to_a_connection() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        let errors = [error(5, "none", None)];
        let first = notice(dir.path(), "con_a", &errors, now).unwrap();
        assert!(first.starts_with("AGBOARD_TASK_LOAD_ERRORS\n"));
        assert!(first.contains("\"taskId\":5"));
        assert!(first.contains("tasks/5/TASK.md"));
        assert_eq!(notice(dir.path(), "con_a", &errors, now), None);
        // Another connection is told on its own.
        assert!(notice(dir.path(), "con_b", &errors, now).is_some());
    }

    #[test]
    fn a_new_cause_is_reported_and_a_fixed_one_is_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        notice(dir.path(), "con_a", &[error(5, "none", None)], now).unwrap();
        assert!(notice(dir.path(), "con_a", &[error(5, "other", None)], now).is_some());
        assert_eq!(notice(dir.path(), "con_a", &[], now), None);
        assert!(notice(dir.path(), "con_a", &[error(5, "other", None)], now).is_some());
    }

    #[test]
    fn a_folder_still_being_written_waits_for_a_later_hook() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        let errors = [error(5, "none", Some(now))];
        assert_eq!(notice(dir.path(), "con_a", &errors, now), None);
        let later = now + SETTLE;
        assert!(notice(dir.path(), "con_a", &errors, later).is_some());
    }
}
