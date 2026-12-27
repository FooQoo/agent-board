//! The saved remote connection settings, read and written from the command line.
//!
//! `agboard setup remote` and the optional step of `agboard setup` both go
//! through here, so they store exactly as the board's connection dialog does: the
//! settings in the row `monitor_connection` of `agboard.db` (the server's own
//! [`ConfigStore`]).
//!
//! A running server keeps these settings in memory and re-reads the settings when
//! its revision is not the one it holds, so every save here moves the revision
//! forward.

use serde_json::{Value, json};

use super::config::{ConfigError, ConfigStore};
use super::contracts::ConnectionConfig;
use crate::error::{CliError, FileAction};

/// The settings, as the data area's users see them in messages.
const FILE: &str = "agboard.db";

/// What is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub enabled: bool,
    pub revision: u64,
}

impl Saved {
    pub fn to_json(&self) -> Value {
        json!({
            "enabled": self.enabled,
            "provider": "tailscale",
        })
    }

    pub fn human(&self) -> String {
        format!(
            "Enabled: {}\nProvider: tailscale\n",
            if self.enabled { "yes" } else { "no" },
        )
    }
}

/// What to change; `None` leaves a setting as it is.
#[derive(Default)]
pub struct Change {
    pub enabled: Option<bool>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.enabled.is_none()
    }
}

fn file_error(action: FileAction, error: &ConfigError) -> CliError {
    CliError::FileError {
        action,
        file: FILE.to_string(),
        reason: match error {
            ConfigError::Invalid => "the saved settings are not valid".to_string(),
            ConfigError::Io(kind) => kind.clone(),
        },
    }
}

/// The saved settings. A file that cannot be read is an error here.
pub fn read(data_dir: &std::path::Path) -> Result<Saved, CliError> {
    let config = ConfigStore::new(data_dir)
        .load()
        .map_err(|e| file_error(FileAction::Read, &e))?;
    Ok(saved_of(&config))
}

fn saved_of(config: &ConnectionConfig) -> Saved {
    Saved {
        enabled: config.enabled,
        revision: config.revision,
    }
}

/// Save `change`. The settings row is replaced in one step with the revision moved forward, so a
/// running board notices. An unreadable row is replaced, as the board's dialog does.
pub fn apply(data_dir: &std::path::Path, change: Change) -> Result<Saved, CliError> {
    let store = ConfigStore::new(data_dir);
    let lock = store
        .lock()
        .map_err(|e| file_error(FileAction::Write, &e))?;
    let current = store.load().unwrap_or_default();
    let next = ConnectionConfig {
        enabled: change.enabled.unwrap_or(current.enabled),
        revision: current.revision + 1,
    };
    store
        .save(&next)
        .map_err(|e| file_error(FileAction::Write, &e))?;
    drop(lock);
    Ok(saved_of(&next))
}

/// What a save does to a connection that is already up.
pub const APPLIES_NOTE: &str = "Saving does not replace a running connection. The settings apply the next time the connection starts.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_then_a_save_moves_the_revision() {
        let dir = tempfile::tempdir().unwrap();
        let first = read(dir.path()).unwrap();
        assert_eq!((first.enabled, first.revision), (false, 0));
        let saved = apply(
            dir.path(),
            Change {
                enabled: Some(true),
            },
        )
        .unwrap();
        assert_eq!((saved.enabled, saved.revision), (true, 1));
        let again = apply(dir.path(), Change::default()).unwrap();
        assert_eq!((again.enabled, again.revision), (true, 2));
        assert_eq!(read(dir.path()).unwrap(), again);
    }
}
