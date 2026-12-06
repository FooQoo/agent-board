//! Checking version names against a project's list, and recording a task's planned version.

use crate::business::store::{layout, reader};
use crate::business::versions::releases::{effective_release, listed_versions};
use crate::domain::{ProjectId, validate_version_name};
use crate::error::CliError;

use chrono::{DateTime, Utc};

use crate::business::store::model::{HistoryRecord, TaskFile};
use crate::business::store::ops::{reason_or_default, stamp};
use crate::business::versions::VersionChoice;

fn invalid(message: impl Into<String>) -> CliError {
    CliError::InvalidArgument {
        message: message.into(),
        command: None,
    }
}

/// The concrete version a choice stands for, checked against the project's list. A release
/// version whose file is missing counts as no release version.
pub(in crate::business) fn resolve(
    shared: &std::path::Path,
    project: &ProjectId,
    choice: &VersionChoice,
) -> Result<Option<String>, CliError> {
    let file = reader::read_project_file(shared, project)?;
    let listed = listed_versions(&layout::project_dir(shared, project));
    match choice {
        VersionChoice::Unset => Ok(None),
        VersionChoice::Release => effective_release(&listed, file.release_version.as_deref())
            .map(Some)
            .ok_or(CliError::NoReleaseVersion),
        VersionChoice::Named(name) => {
            let name = validate_version_name(name)?;
            if listed.contains(&name) {
                Ok(Some(name))
            } else {
                Err(invalid(format!(
                    "The project has no version {name}. Add it first."
                )))
            }
        }
    }
}

/// [`FileStore::apply_version`] with the history language given, for a task that is not saved
/// yet: set `target` and record the change. Unchanged is `false` and records nothing.
pub(in crate::business) fn apply_version_in(
    task: &mut TaskFile,
    target: Option<String>,
    language: crate::business::store::history_language::HistoryLanguage,
    now: DateTime<Utc>,
) -> Result<bool, CliError> {
    if task.planned_version == target {
        return Ok(false);
    }
    let at = stamp(now);
    let from = task.planned_version.take();
    let english = format!(
        "Changed planned version from {} to {}.",
        from.as_deref().unwrap_or("none"),
        target.as_deref().unwrap_or("none")
    );
    let japanese = format!(
        "リリース予定のバージョンを{}から{}に変更しました。",
        from.as_deref().unwrap_or("なし"),
        target.as_deref().unwrap_or("なし")
    );
    let reason = reason_or_default(None, language.text(&english, &japanese).to_owned())?;
    task.history.push(HistoryRecord {
        at,
        reason,
        by: crate::business::store::writer::by(),
    });
    task.planned_version = target;
    task.updated_at = at;
    Ok(true)
}
