//! One batch of changes: records and files, committed in one database transaction.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::recover_locked;
use crate::business::decisions::record::question_number;
use crate::business::store::file_intents::{
    Change, Intent, apply_intent, bump_revision, record_intent,
};
use crate::business::store::io::write_error;
use crate::business::store::ops::save::content_digest;
use crate::business::store::records::{self, Record};
use crate::business::store::validate::EpicId;
use crate::error::CliError;
use crate::foundation::database;

/// One target of a batch: its project-relative path and its bytes before and after (`None`: it
/// does not exist).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FileChange {
    pub target: PathBuf,
    pub old: Option<Vec<u8>>,
    pub new: Option<Vec<u8>>,
}

/// Why a batch failed, and whether it had passed its commit point when it did. What a committed
/// batch names stays: its files are rolled forward.
#[derive(Debug)]
pub struct BatchFailure {
    pub error: CliError,
    pub committed: bool,
}

impl BatchFailure {
    /// A failure before the commit point.
    pub fn before(error: CliError) -> Self {
        Self {
            error,
            committed: false,
        }
    }

    /// A failure after the commit point.
    pub fn after(error: CliError) -> Self {
        Self {
            error,
            committed: true,
        }
    }
}

fn label(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Only a message file, the files of a task or an epic, and the connections file may be part of
/// a batch.
fn validate_target(project: &Path, target: &Path) -> Result<(), CliError> {
    let parts: Vec<Option<&str>> = target
        .components()
        .map(|c| match c {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    let ok = match parts.as_slice() {
        [Some(".internal"), Some("connections.json")] => true,
        [Some("qa"), Some(id), Some("QA.md")] => question_number(id).is_some(),
        [Some("tasks"), Some(id), Some("task.json" | "TASK.md")] => {
            !id.starts_with('0')
                && id.bytes().all(|b| b.is_ascii_digit())
                && id.parse::<i64>().is_ok_and(|n| n > 0)
        }
        [Some("epics"), Some(id), Some("epic.json" | "EPIC.md")] => id.parse::<EpicId>().is_ok(),
        _ => false,
    };
    if !ok {
        return Err(write_error(
            &label(target),
            "Batch targets must be message, task, epic or connections files.",
        ));
    }
    reject_symlinks(project, target)
}

fn reject_symlinks(project: &Path, relative: &Path) -> Result<(), CliError> {
    let mut path = project.to_path_buf();
    for component in relative.components() {
        path.push(component.as_os_str());
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(write_error(
                    &label(relative),
                    "Board paths cannot contain symbolic links.",
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(write_error(&label(relative), error)),
        }
    }
    Ok(())
}

fn read_optional(project: &Path, target: &Path) -> Result<Option<Vec<u8>>, CliError> {
    match fs::read(project.join(target)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(write_error(&label(target), e)),
    }
}

/// Save every change, or none of them. Each `old` must still match its record or file.
pub fn save_batch_locked(project: &Path, changes: Vec<FileChange>) -> Result<(), CliError> {
    save_batch_reporting(project, changes).map_err(|failure| failure.error)
}

/// `save_batch_locked`, telling the caller whether a failure came after the commit point.
pub fn save_batch_reporting(project: &Path, changes: Vec<FileChange>) -> Result<(), BatchFailure> {
    let (shared, project_id) = records::locate(project).ok_or_else(|| {
        BatchFailure::before(write_error(&label(project), "Not a project folder."))
    })?;
    recover_locked(project).map_err(BatchFailure::before)?;
    for change in &changes {
        validate_target(project, &change.target).map_err(BatchFailure::before)?;
    }
    let mut connection = records::connection(shared).map_err(BatchFailure::before)?;
    let mut emptied = Vec::new();
    let intents = database::write_on(&mut connection, |tx| {
        let mut intents: Vec<Intent> = Vec::new();
        let mut changed = false;
        for change in &changes {
            let changed_before =
                || write_error(&label(&change.target), "The file changed before saving.");
            if let Some(record) = Record::in_project(project_id, &change.target) {
                if record.read(tx)? != change.old {
                    return Err(changed_before());
                }
                if change.old != change.new {
                    record.write(tx, change.new.as_deref())?;
                    changed = true;
                }
                if change.new.is_none() {
                    emptied.push(project.join(&change.target));
                }
                continue;
            }
            if read_optional(project, &change.target)? != change.old {
                return Err(changed_before());
            }
            if change.old == change.new {
                continue;
            }
            let path = format!(
                "projects/{project_id}/{}",
                change.target.to_string_lossy().replace('\\', "/")
            );
            let old_digest = change.old.as_deref().map(content_digest);
            let write = match change.new.as_deref() {
                Some(bytes) => Change::Write(bytes),
                None => Change::Delete,
            };
            intents.push(record_intent(
                tx,
                project_id,
                &path,
                old_digest.as_deref(),
                write,
            )?);
            changed = true;
        }
        if changed {
            bump_revision(tx, project_id)?;
        }
        Ok::<_, CliError>(intents)
    })
    .map_err(BatchFailure::before)?;
    // Past the commit point: the files follow, and a failure is rolled forward by recovery.
    for intent in &intents {
        apply_intent(&connection, shared, intent).map_err(BatchFailure::after)?;
        if intent.new_bytes.is_none() {
            remove_empty_parent(&shared_path(shared, &intent.path));
        }
    }
    // A deleted record's folder goes too when nothing is left in it, as a deleted message's.
    for path in &emptied {
        remove_empty_parent(path);
    }
    Ok(())
}

fn shared_path(shared: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(shared.to_path_buf(), |acc, part| acc.join(part))
}

/// A deleted file's folder goes too when nothing is left in it, as a deleted message's folder.
fn remove_empty_parent(file: &Path) {
    if let Some(parent) = file.parent()
        && fs::read_dir(parent).is_ok_and(|mut entries| entries.next().is_none())
    {
        let _ = fs::remove_dir(parent);
    }
}

#[cfg(test)]
mod tests;
