//! The display preferences (language and color theme), kept in the app's database `agboard.db`
//! as the row `preferences` of `app_documents`. The row is the app's own state, not a shared
//! project file.
//!
//! A missing, invalid, or unreadable row reads as the defaults. A save reads and replaces the row
//! in one transaction, and a failed save leaves the old row as it was.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::foundation::database::{DatabaseError, documents};

/// The only format this build reads and writes.
const FORMAT_VERSION: u32 = 1;
const ROW: &str = "preferences";
pub(crate) const LOCALES: [&str; 2] = ["en", "ja"];
pub(crate) const MODES: [&str; 2] = ["light", "dark"];
pub(crate) const ACCENTS: [&str; 12] = [
    "blue", "sky", "cyan", "teal", "green", "lime", "yellow", "orange", "red", "pink", "purple",
    "gray",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Theme {
    pub mode: String,
    pub accent: String,
}

/// The saved preferences as the API and the change notice carry them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preferences {
    pub locale: String,
    pub theme: Theme,
    pub revision: u64,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            locale: "en".to_string(),
            theme: Theme {
                mode: "light".to_string(),
                accent: "blue".to_string(),
            },
            revision: 0,
        }
    }
}

/// What a save may change. A field that is not sent keeps its saved value.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Patch {
    pub locale: Option<String>,
    pub theme: Option<Theme>,
}

/// The saved row, as written. Unknown keys make it invalid.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredFile {
    format_version: u32,
    revision: u64,
    locale: String,
    theme: Theme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpdateError {
    /// The patch names a field that is not allowed, or a value that is not valid.
    Invalid,
    /// The row could not be written. Nothing was changed.
    Unavailable,
}

impl From<DatabaseError> for UpdateError {
    fn from(_: DatabaseError) -> Self {
        Self::Unavailable
    }
}

/// Reads and replaces the preferences row. A save is one transaction, so two saves never
/// interleave their read and write.
#[derive(Debug, Clone)]
pub(crate) struct PreferencesStore {
    db: PathBuf,
}

impl PreferencesStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            db: documents::database_in(data_dir),
        }
    }

    /// The saved preferences, or the defaults when the row cannot be used.
    pub(crate) fn load(&self) -> Preferences {
        self.read_saved().unwrap_or_default()
    }

    /// Applies the sent fields and saves the result as the next revision.
    pub(crate) fn update(&self, patch: Patch) -> Result<Preferences, UpdateError> {
        if patch.locale.is_none() && patch.theme.is_none() {
            return Err(UpdateError::Invalid);
        }
        documents::update(&self.db, ROW, |text| {
            let saved = text.as_deref().and_then(parse);
            // A valid row continues its own count. A save that starts from the
            // defaults (missing or invalid row) takes the current time in
            // milliseconds when that is larger, so the revision stays above any
            // revision an open page may already have shown.
            let revision = match &saved {
                Some(row) => row.revision + 1,
                None => (Preferences::default().revision + 1).max(unix_millis()),
            };
            let current = saved.unwrap_or_default();
            let next = Preferences {
                locale: match patch.locale {
                    Some(locale) if LOCALES.contains(&locale.as_str()) => locale,
                    Some(_) => return Err(UpdateError::Invalid),
                    None => current.locale,
                },
                theme: match patch.theme {
                    Some(theme) if valid_theme(&theme) => theme,
                    Some(_) => return Err(UpdateError::Invalid),
                    None => current.theme,
                },
                revision,
            };
            let stored = serde_json::to_string_pretty(&StoredFile {
                format_version: FORMAT_VERSION,
                revision: next.revision,
                locale: next.locale.clone(),
                theme: next.theme.clone(),
            })
            .map_err(|_| UpdateError::Unavailable)?;
            Ok((Some(stored), next))
        })
    }

    /// The saved preferences, or `None` when the row cannot be used.
    pub(crate) fn read_saved(&self) -> Option<Preferences> {
        parse(&documents::read(&self.db, ROW).ok()??)
    }
}

fn parse(text: &str) -> Option<Preferences> {
    let stored = serde_json::from_str::<StoredFile>(text).ok()?;
    let valid = stored.format_version == FORMAT_VERSION
        && LOCALES.contains(&stored.locale.as_str())
        && valid_theme(&stored.theme);
    valid.then_some(Preferences {
        locale: stored.locale,
        theme: stored.theme,
        revision: stored.revision,
    })
}

fn unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn valid_theme(theme: &Theme) -> bool {
    MODES.contains(&theme.mode.as_str()) && ACCENTS.contains(&theme.accent.as_str())
}

#[cfg(test)]
mod tests;
