//! The saved, non-secret settings, kept in the app's database `agboard.db` as the row
//! `monitor_connection` of `app_documents`.
//!
//! The row is the app's own state, not something a person edits. It holds
//! only what the contract allows on disk. Tokens, passcodes and sessions are
//! never written here.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::contracts::{ConnectionConfig, Provider};
use crate::foundation::database::documents;

/// The only format this build reads and writes.
pub const FORMAT_VERSION: u32 = 1;

/// The data area's internal folder, next to the project `.internal/` folders in name. It holds
/// the lock file of the settings.
const INTERNAL_DIR: &str = ".internal";
const ROW: &str = "monitor_connection";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredFile {
    format_version: u32,
    revision: u64,
    enabled: bool,
    /// Absent means ngrok.
    #[serde(default)]
    provider: Provider,
    /// Absent in rows written before the domain was a setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    domain: Option<String>,
}

/// Why the saved settings could not be read or written. Never carries the stored text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// The row exists but is not a valid version 1 settings document.
    Invalid,
    /// The database could not be read or written.
    Io(String),
}

/// An exclusive lock, across processes, on the settings. Whoever reads the settings in order
/// to change them (this server, `agboard setup remote`) holds it from the read to the save, so
/// two writers never both build on the same revision. Released when dropped.
pub struct ConfigLock(#[allow(dead_code)] Option<std::fs::File>);

/// Reads and replaces the settings row.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    data_dir: PathBuf,
}

impl ConfigStore {
    /// The data area this store is in.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Take the exclusive lock, waiting for the holder (who keeps it only for a read and a
    /// save). When the lock cannot be taken the caller must not write.
    pub fn lock(&self) -> Result<ConfigLock, ConfigError> {
        let io = |e: std::io::Error| ConfigError::Io(e.kind().to_string());
        let dir = self.data_dir.join(INTERNAL_DIR);
        create_private_dir(&dir).map_err(io)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("monitor-connection.lock"))
            .map_err(io)?;
        loop {
            match file.lock() {
                Ok(()) => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(io(error)),
            }
        }
        Ok(ConfigLock(Some(file)))
    }

    pub fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_path_buf(),
        }
    }

    fn db(&self) -> PathBuf {
        documents::database_in(&self.data_dir)
    }

    /// The saved settings, or the disabled defaults when there is no row.
    pub fn load(&self) -> Result<ConnectionConfig, ConfigError> {
        let text = match documents::read(&self.db(), ROW) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(ConnectionConfig::default()),
            Err(e) => return Err(ConfigError::Io(e.to_string())),
        };
        let stored: StoredFile = serde_json::from_str(&text).map_err(|_| ConfigError::Invalid)?;
        if stored.format_version != FORMAT_VERSION {
            return Err(ConfigError::Invalid);
        }
        Ok(ConnectionConfig {
            enabled: stored.enabled,
            revision: stored.revision,
            provider: stored.provider,
            // A saved value that is not a plain host name is not used.
            domain: stored
                .domain
                .as_deref()
                .and_then(super::types::parse_domain),
        })
    }

    /// Replace the row in one transaction. On failure the previous row is left as it was.
    pub fn save(&self, config: &ConnectionConfig) -> Result<(), ConfigError> {
        let stored = StoredFile {
            format_version: FORMAT_VERSION,
            revision: config.revision,
            enabled: config.enabled,
            provider: config.provider,
            domain: config.domain.clone(),
        };
        let mut text =
            serde_json::to_string_pretty(&stored).map_err(|e| ConfigError::Io(e.to_string()))?;
        text.push('\n');
        documents::update(&self.db(), ROW, |_| Ok((Some(text), ())))
            .map_err(|e: crate::foundation::database::DatabaseError| ConfigError::Io(e.to_string()))
    }
}

pub(crate) fn write_private_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::other("no parent folder"))?;
    create_private_dir(dir)?;
    let mut nonce = [0u8; 8];
    getrandom::fill(&mut nonce).map_err(|e| std::io::Error::other(e.to_string()))?;
    let suffix: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let temp = dir.join(format!(".{name}.tmp-{suffix}"));
    let result = (|| -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)?;
        crate::business::store::io::sync_dir(dir)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(dir: &Path) -> String {
        documents::read(&documents::database_in(dir), ROW)
            .unwrap()
            .unwrap()
    }

    fn put(dir: &Path, text: &str) {
        documents::put_for_test(&documents::database_in(dir), ROW, text);
    }

    fn sample() -> ConnectionConfig {
        ConnectionConfig {
            enabled: true,
            revision: 3,
            provider: Provider::Tailscale,
            domain: Some("example.ngrok-free.dev".to_string()),
        }
    }

    #[test]
    fn missing_row_is_the_disabled_default() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            ConfigStore::new(dir.path()).load().unwrap(),
            ConnectionConfig::default()
        );
    }

    #[test]
    fn saves_and_loads_the_row() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        store.save(&sample()).unwrap();
        assert_eq!(store.load().unwrap(), sample());
        assert!(row(dir.path()).contains("\"formatVersion\": 1"));
    }

    #[test]
    fn unknown_fields_and_versions_are_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        store.save(&sample()).unwrap();
        let text = row(dir.path());
        put(
            dir.path(),
            &text.replace("\"formatVersion\": 1", "\"formatVersion\": 2"),
        );
        assert_eq!(store.load(), Err(ConfigError::Invalid));
        put(dir.path(), "not json");
        assert_eq!(store.load(), Err(ConfigError::Invalid));
        // A file with fields this build does not know (the Google sign-in) is not read.
        let stale = r#"{"formatVersion":1,"revision":1,"enabled":true,"allowEmails":["a@x.com"],"oauthApp":"managed"}"#;
        put(dir.path(), stale);
        assert_eq!(store.load(), Err(ConfigError::Invalid));
    }

    #[test]
    fn the_saved_row_holds_only_the_non_secret_settings() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        store.save(&sample()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&row(dir.path())).unwrap();
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort();
        assert_eq!(
            keys,
            ["domain", "enabled", "formatVersion", "provider", "revision"]
        );
    }

    #[test]
    fn a_row_without_a_domain_loads_and_a_bad_domain_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        store
            .save(&ConnectionConfig {
                enabled: true,
                revision: 1,
                provider: Provider::Ngrok,
                domain: None,
            })
            .unwrap();
        assert!(!row(dir.path()).contains("domain"));
        assert_eq!(store.load().unwrap().domain, None);
        assert_eq!(store.load().unwrap().provider, Provider::Ngrok);
        put(
            dir.path(),
            r#"{"formatVersion":1,"revision":1,"enabled":true,"domain":"https://a.ngrok.app/x"}"#,
        );
        assert_eq!(store.load().unwrap().domain, None);
    }
}
