//! What the hook delivered earlier in one agent session, so that it adds
//! context only when something changed. The state is a small file under the
//! data area, keyed by a hash of the session ID, and is removed when the
//! session ends. Every failure to read or write it means "deliver as before".

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::nudge::Reminder;

/// A state file this old belongs to a session that never reported its end
/// (Codex has no end event) and is removed at the next session start.
const STALE_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionState {
    /// The board `version` of the last progress table delivered.
    #[serde(default)]
    pub version: Option<String>,
    /// Keys of the reminders shown in that table.
    #[serde(default)]
    pub reminders: Vec<String>,
    /// Tasks the Stop hook already asked this session to start.
    #[serde(default)]
    pub next_task_sent: Vec<i64>,
}

/// The key a reminder is remembered by: the rule and what it is about.
pub(crate) fn reminder_key(reminder: &Reminder) -> String {
    format!(
        "{}|{:?}|{:?}|{:?}",
        reminder.rule, reminder.task_id, reminder.message_id, reminder.epic_id
    )
}

impl SessionState {
    /// Whether a table at `version` with `reminders` has anything the agent
    /// has not been shown: a changed board or a reminder not shown before.
    pub(crate) fn has_news(&self, version: &str, reminders: &[String]) -> bool {
        self.version.as_deref() != Some(version)
            || reminders.iter().any(|r| !self.reminders.contains(r))
    }
}

fn path_of(data_dir: &Path, key: &str) -> PathBuf {
    let name: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    data_dir.join("hook-sessions").join(format!("{name}.json"))
}

pub(crate) fn load(data_dir: &Path, key: &str) -> SessionState {
    std::fs::read(path_of(data_dir, key))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn save(data_dir: &Path, key: &str, state: &SessionState) {
    let path = path_of(data_dir, key);
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(text) = serde_json::to_vec(state) else {
        return;
    };
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

pub(crate) fn remove(data_dir: &Path, key: &str) {
    let _ = std::fs::remove_file(path_of(data_dir, key));
}

/// Remove the files of sessions that never ended.
pub(crate) fn prune(data_dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(data_dir.join("hook-sessions")) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > STALE_AFTER));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_is_a_new_version_or_a_new_reminder() {
        let state = SessionState {
            version: Some("v1".into()),
            reminders: vec!["a".into()],
            next_task_sent: vec![],
        };
        assert!(!state.has_news("v1", &["a".into()]));
        assert!(!state.has_news("v1", &[]));
        assert!(state.has_news("v2", &["a".into()]));
        assert!(state.has_news("v1", &["a".into(), "b".into()]));
        assert!(SessionState::default().has_news("v1", &[]));
    }

    #[test]
    fn state_round_trips_and_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let state = SessionState {
            version: Some("v1".into()),
            reminders: vec!["a".into()],
            next_task_sent: vec![3],
        };
        save(dir.path(), "claude:0123", &state);
        assert_eq!(load(dir.path(), "claude:0123"), state);
        remove(dir.path(), "claude:0123");
        assert_eq!(load(dir.path(), "claude:0123"), SessionState::default());
    }

    #[test]
    fn prune_removes_only_old_files() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), "claude:old", &SessionState::default());
        let later = SystemTime::now() + STALE_AFTER + Duration::from_secs(60);
        prune(dir.path(), SystemTime::now());
        assert!(path_of(dir.path(), "claude:old").exists());
        prune(dir.path(), later);
        assert!(!path_of(dir.path(), "claude:old").exists());
    }
}
