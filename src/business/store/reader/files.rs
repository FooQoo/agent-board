//! Parsing one shared JSON file, and turning tolerated errors into problems.

use std::fs;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::CliError;
use crate::business::store::model::{EpicFile, Problem, TaskMetadata};
use crate::business::store::validate;

/// Parse one shared JSON file. Syntax errors, the `formatVersion` gate, and
/// the strict shape (unknown or missing fields) are all reported here.
pub(crate) fn parse_file<T: DeserializeOwned>(bytes: &[u8], label: &str) -> Result<T, CliError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| CliError::FileInvalid {
        file: label.to_string(),
        field: String::new(),
        reason: format!("The JSON is malformed: {e}."),
    })?;
    validate::check_format_version(&value, label)?;
    serde_json::from_value(value).map_err(|e| {
        let message = e.to_string();
        CliError::FileInvalid {
            file: label.to_string(),
            field: message.split('`').nth(1).unwrap_or("").to_string(),
            reason: message,
        }
    })
}

fn parse_entity<T: DeserializeOwned>(bytes: &[u8], label: &str) -> Result<T, CliError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| CliError::FileInvalid {
        file: label.to_string(),
        field: String::new(),
        reason: format!("The JSON is malformed: {e}."),
    })?;
    validate::check_entity_format_version(&value, label)?;
    serde_json::from_value(value).map_err(|e| {
        let message = e.to_string();
        CliError::FileInvalid {
            file: label.to_string(),
            field: message.split('`').nth(1).unwrap_or("").to_string(),
            reason: message,
        }
    })
}

pub(super) fn parse_task_metadata(bytes: &[u8], label: &str) -> Result<TaskMetadata, CliError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| CliError::FileInvalid {
        file: label.to_string(),
        field: String::new(),
        reason: format!("The JSON is malformed: {e}."),
    })?;
    validate::check_format_version_expected(
        &value,
        label,
        crate::business::store::layout::TASK_FORMAT_VERSION,
    )?;
    serde_json::from_value(value).map_err(|e| {
        let message = e.to_string();
        CliError::FileInvalid {
            file: label.to_string(),
            field: message.split('`').nth(1).unwrap_or("").to_string(),
            reason: message,
        }
    })
}

/// Parse an `epic.json`: its format versions are handled here.
pub(crate) fn parse_epic_file(bytes: &[u8], label: &str) -> Result<EpicFile, CliError> {
    parse_entity(bytes, label)
}

/// The problem a tolerated read error stands for, with the file label kept.
pub(crate) fn problem_of(error: CliError) -> Problem {
    match error {
        CliError::FileInvalid {
            file,
            field,
            reason,
        } => Problem {
            file,
            field,
            reason,
        },
        CliError::FormatUnsupported {
            file,
            version,
            expected,
        } => Problem {
            file,
            field: "formatVersion".into(),
            reason: format!("Only formatVersion {expected} is supported, found {version}."),
        },
        CliError::FileUnreadable { file, reason } => Problem {
            file,
            field: String::new(),
            reason,
        },
        other => Problem {
            file: String::new(),
            field: String::new(),
            reason: other.reason(),
        },
    }
}

pub(super) fn file_time(path: &Path) -> Option<DateTime<Utc>> {
    // A pinned clock (AGBOARD_FIXED_NOW) also pins the dates read from file times, which the board shows on cards.
    if let Some(fixed) = crate::clock::fixed_now() {
        return Some(fixed);
    }
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    DateTime::from_timestamp(DateTime::<Utc>::from(modified).timestamp(), 0)
}
