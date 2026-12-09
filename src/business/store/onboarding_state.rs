//! The first-run guide's state: the row `onboarding` of `app_documents` in the data area's
//! database. It records only whether this data area has already seen the guide, and how it
//! ended. The guide itself runs in the web UI.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::io;
use crate::error::CliError;
use crate::foundation::database::documents;

/// The only format this build writes.
pub const STATE_FORMAT_VERSION: u32 = 2;

const ROW: &str = "onboarding";
/// How the row is named in errors.
const LABEL: &str = "agboard.db (onboarding)";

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

/// The `onboarding` row.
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

/// Read the state; a data area without the row has never shown the guide. A row of any other
/// format version is invalid.
pub fn read(shared: &Path) -> Result<OnboardingFile, CliError> {
    match documents::read(&super::layout::database_file(shared), ROW)? {
        None => Ok(OnboardingFile::fresh()),
        Some(text) => parse(&text),
    }
}

fn parse(text: &str) -> Result<OnboardingFile, CliError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| io::read_error(LABEL, error))?;
    match value.get("formatVersion").and_then(|v| v.as_u64()) {
        Some(version) if version == u64::from(STATE_FORMAT_VERSION) => {
            serde_json::from_value(value).map_err(|error| io::read_error(LABEL, error))
        }
        other => Err(io::read_error(
            LABEL,
            format!(
                "unsupported format version {}",
                other.map_or("(missing)".to_string(), |v| v.to_string())
            ),
        )),
    }
}

/// Record `status` in one transaction. A saved row that cannot be read is an error, and nothing
/// is written.
pub fn record(shared: &Path, status: GuideStatus) -> Result<OnboardingFile, CliError> {
    documents::update(&super::layout::database_file(shared), ROW, |text| {
        if let Some(text) = text {
            parse(&text)?;
        }
        let file = OnboardingFile::with_status(status);
        let text =
            serde_json::to_string_pretty(&file).map_err(|error| io::write_error(LABEL, error))?;
        Ok((Some(text), file))
    })
}
