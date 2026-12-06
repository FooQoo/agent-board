//! The first-run guide's state: one file for the whole shared directory,
//! `shared/.internal/onboarding.json`. It records only whether this data area has
//! already seen the guide, and how it ended. The guide itself runs in the web UI.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::io;
use super::lock::WriteLock;
use crate::error::CliError;

/// The only format this build writes.
pub const STATE_FORMAT_VERSION: u32 = 2;

pub fn state_file(shared: &Path) -> PathBuf {
    shared.join(".internal").join("onboarding.json")
}

pub fn state_lock(shared: &Path) -> PathBuf {
    shared.join(".internal").join("onboarding.lock")
}

/// Whether this data area has seen the guide, and how it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuideStatus {
    Unseen,
    Completed,
    Skipped,
}

/// How a person left the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuideOutcome {
    Completed,
    Skipped,
}

impl From<GuideOutcome> for GuideStatus {
    fn from(outcome: GuideOutcome) -> GuideStatus {
        match outcome {
            GuideOutcome::Completed => GuideStatus::Completed,
            GuideOutcome::Skipped => GuideStatus::Skipped,
        }
    }
}

/// `onboarding.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OnboardingFile {
    pub format_version: u32,
    pub status: GuideStatus,
}

impl OnboardingFile {
    /// The state of a data area that has never shown the guide.
    pub fn fresh() -> OnboardingFile {
        OnboardingFile::with_status(GuideStatus::Unseen)
    }

    pub fn with_status(status: GuideStatus) -> OnboardingFile {
        OnboardingFile {
            format_version: STATE_FORMAT_VERSION,
            status,
        }
    }
}

/// Read the state; a data area without the file has never shown the guide. A file of any
/// other format version is an invalid file.
pub fn read(shared: &Path) -> Result<OnboardingFile, CliError> {
    let path = state_file(shared);
    let label = super::layout::shared_label(shared, &path);
    if !path.exists() {
        return Ok(OnboardingFile::fresh());
    }
    let text = io::read_text(&path, &label)?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| io::read_error(&label, error))?;
    match value.get("formatVersion").and_then(|v| v.as_u64()) {
        Some(version) if version == u64::from(STATE_FORMAT_VERSION) => {
            serde_json::from_value(value).map_err(|error| io::read_error(&label, error))
        }
        other => Err(io::read_error(
            &label,
            format!(
                "unsupported format version {}",
                other.map_or("(missing)".to_string(), |v| v.to_string())
            ),
        )),
    }
}

/// Save the state atomically.
pub fn write(shared: &Path, file: &OnboardingFile) -> Result<(), CliError> {
    let path = state_file(shared);
    let label = super::layout::shared_label(shared, &path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| io::write_error(&label, error))?;
    }
    io::write_json(&path, file, &label)
}

/// Run `action` while holding the guide's lock. The guide's lock is taken before
/// any project lock, so an operation may take a project lock inside it.
pub fn with_lock<T>(
    shared: &Path,
    action: impl FnOnce() -> Result<T, CliError>,
) -> Result<T, CliError> {
    let lock_path = state_lock(shared);
    if let Some(dir) = lock_path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| {
            io::write_error(&super::layout::shared_label(shared, &lock_path), error)
        })?;
    }
    let _lock = WriteLock::acquire(&lock_path)?;
    action()
}
