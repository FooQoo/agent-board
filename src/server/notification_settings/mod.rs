//! Which notifications the phone receives, kept in the app's database `agboard.db` as the row
//! `notification_settings` of `app_documents`. The row is the app's own state, not a shared
//! project file.
//!
//! This module is the one definition of the kinds, the summary interval, and their defaults. The Web Push delivery side reads the saved value with
//! [`NotificationSettingsStore::load`]. A missing, invalid, or unreadable row
//! reads as the defaults. A save reads and replaces the row in one transaction, and a failed
//! save leaves the old row as it was.

pub(crate) mod http;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::foundation::database::{DatabaseError, documents};

/// The only format this build reads and writes.
const FORMAT_VERSION: u32 = 1;
const ROW: &str = "notification_settings";

/// The kinds of notification. Each is switched on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "KindsWire")]
pub(crate) struct Kinds {
    /// A result (an intermediate draft or a final) was recorded on a task.
    pub results: bool,
    /// A history entry was added to a task.
    pub history: bool,
    /// A periodic summary of the results was recorded.
    pub summary: bool,
}

/// How [`Kinds`] is read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KindsWire {
    results: bool,
    /// The retired questions kind: rows and pages from before its removal still carry it, so it
    /// is read and ignored.
    #[serde(default, rename = "questions")]
    _questions: Option<bool>,
    history: bool,
    /// Absent from files and pages that predate the summary kind: it reads as on.
    #[serde(default)]
    summary: Option<bool>,
}

impl From<KindsWire> for Kinds {
    fn from(wire: KindsWire) -> Self {
        Self {
            results: wire.results,
            history: wire.history,
            summary: wire.summary.unwrap_or(true),
        }
    }
}

/// The intervals, in minutes, at which the server records a summary. `0` is off: nothing is
/// recorded.
pub(crate) const SUMMARY_INTERVALS: [u32; 5] = [0, 30, 60, 120, 240];
/// The interval of settings that do not say: every hour.
pub(crate) const DEFAULT_SUMMARY_INTERVAL: u32 = 60;

/// How often summaries are recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SummarySettings {
    /// One of [`SUMMARY_INTERVALS`]; `0` records no summary.
    pub interval_minutes: u32,
}

impl SummarySettings {
    fn valid(self) -> bool {
        SUMMARY_INTERVALS.contains(&self.interval_minutes)
    }
}

impl Default for SummarySettings {
    fn default() -> Self {
        Self {
            interval_minutes: DEFAULT_SUMMARY_INTERVAL,
        }
    }
}

/// The saved notification settings as the API carries them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NotificationSettings {
    pub kinds: Kinds,
    pub summary: SummarySettings,
    pub revision: u64,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            kinds: Kinds {
                results: true,
                history: false,
                summary: true,
            },
            summary: SummarySettings::default(),
            revision: 0,
        }
    }
}

/// What a save may change: the kinds, with all of their fields.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Patch {
    pub kinds: Option<Kinds>,
    pub summary: Option<SummarySettings>,
}

/// The saved row, as written. Unknown keys make it invalid.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredFile {
    format_version: u32,
    revision: u64,
    kinds: Kinds,
    /// Absent from rows saved before summaries existed: it reads as the default and the row is
    /// left as it is until the next save.
    #[serde(default)]
    summary: Option<SummarySettings>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpdateError {
    /// The patch has nothing to save.
    Invalid,
    /// The row could not be written. Nothing was changed.
    Unavailable,
}

impl From<DatabaseError> for UpdateError {
    fn from(_: DatabaseError) -> Self {
        Self::Unavailable
    }
}

/// Reads and replaces the notification settings row. A save is one transaction, so two saves
/// never interleave their read and write.
#[derive(Debug, Clone)]
pub(crate) struct NotificationSettingsStore {
    db: PathBuf,
}

impl NotificationSettingsStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            db: documents::database_in(data_dir),
        }
    }

    /// The saved settings, or the defaults when the row cannot be used. The
    /// delivery side calls this each time it decides what to send.
    pub(crate) fn load(&self) -> NotificationSettings {
        self.read_saved().unwrap_or_default()
    }

    /// Applies the sent groups and saves the result as the next revision.
    pub(crate) fn update(&self, patch: Patch) -> Result<NotificationSettings, UpdateError> {
        if (patch.kinds.is_none() && patch.summary.is_none())
            || patch.summary.is_some_and(|s| !s.valid())
        {
            return Err(UpdateError::Invalid);
        }
        documents::update(&self.db, ROW, |text| {
            let saved = text.as_deref().and_then(parse);
            // A valid row continues its own count. A save that starts from the
            // defaults takes the current time in milliseconds when that is larger,
            // so the revision stays above any revision an open page showed.
            let revision = match &saved {
                Some(row) => row.revision + 1,
                None => 1u64.max(unix_millis()),
            };
            let current = saved.unwrap_or_default();
            let next = NotificationSettings {
                kinds: patch.kinds.unwrap_or(current.kinds),
                summary: patch.summary.unwrap_or(current.summary),
                revision,
            };
            let stored = serde_json::to_string_pretty(&StoredFile {
                format_version: FORMAT_VERSION,
                revision: next.revision,
                kinds: next.kinds,
                summary: Some(next.summary),
            })
            .map_err(|_| UpdateError::Unavailable)?;
            Ok((Some(stored), next))
        })
    }

    fn read_saved(&self) -> Option<NotificationSettings> {
        parse(&documents::read(&self.db, ROW).ok()??)
    }
}

fn parse(text: &str) -> Option<NotificationSettings> {
    let stored = serde_json::from_str::<StoredFile>(text).ok()?;
    if stored.format_version != FORMAT_VERSION {
        return None;
    }
    Some(NotificationSettings {
        kinds: stored.kinds,
        summary: stored.summary.filter(|s| s.valid()).unwrap_or_default(),
        revision: stored.revision,
    })
}

fn unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
