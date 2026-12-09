//! What the hook delivered earlier in one agent session, so that it adds
//! context only when something changed. The state is a row of
//! `app_hook_sessions` in `agboard.db`, keyed by the session, with the time
//! it was last written. Every failure to read or write it means "deliver as
//! before".

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::foundation::database::{documents, hook_sessions};

/// A state this old belongs to a session that never reported its end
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

impl SessionState {
    /// Whether a table at `version` with `reminders` has anything the agent
    /// has not been shown: a changed board or a reminder not shown before.
    pub(crate) fn has_news(&self, version: &str, reminders: &[String]) -> bool {
        self.version.as_deref() != Some(version)
            || reminders.iter().any(|r| !self.reminders.contains(r))
    }
}

/// The database of the data area. A data area without one keeps no state: the
/// hook never creates the database.
fn database(data_dir: &Path) -> Option<PathBuf> {
    Some(documents::database_in(data_dir)).filter(|path| path.is_file())
}

fn unix_seconds(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

pub(crate) fn load(data_dir: &Path, key: &str) -> SessionState {
    database(data_dir)
        .and_then(|db| hook_sessions::read(&db, key).ok().flatten())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn save(data_dir: &Path, key: &str, state: &SessionState) {
    let (Some(db), Ok(text)) = (database(data_dir), serde_json::to_string(state)) else {
        return;
    };
    let _ = hook_sessions::write(&db, key, &text, unix_seconds(SystemTime::now()));
}

/// Remove the states of sessions that have not been seen for a long time.
pub(crate) fn prune(data_dir: &Path, now: SystemTime) {
    if let Some(db) = database(data_dir) {
        let _ = hook_sessions::prune(&db, unix_seconds(now) - STALE_AFTER.as_secs() as i64);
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
    fn state_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        with_database(dir.path());
        let state = SessionState {
            version: Some("v1".into()),
            reminders: vec!["a".into()],
            next_task_sent: vec![3],
        };
        save(dir.path(), "claude:0123", &state);
        assert_eq!(load(dir.path(), "claude:0123"), state);
    }

    #[test]
    fn prune_removes_only_old_states() {
        let dir = tempfile::tempdir().unwrap();
        with_database(dir.path());
        let kept = |key: &str| {
            hook_sessions::read(&documents::database_in(dir.path()), key)
                .unwrap()
                .is_some()
        };
        save(dir.path(), "claude:old", &SessionState::default());
        let later = SystemTime::now() + STALE_AFTER + Duration::from_secs(60);
        prune(dir.path(), SystemTime::now());
        assert!(kept("claude:old"));
        prune(dir.path(), later);
        assert!(!kept("claude:old"));
    }

    /// The hook keeps state only in a data area that already has its database.
    fn with_database(dir: &Path) {
        crate::foundation::database::open(&documents::database_in(dir)).unwrap();
    }
}
