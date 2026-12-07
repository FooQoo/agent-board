//! One reload of the targets that are due, and the projects it has to read again.

use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;
use std::time::Duration;

use tokio::time::Instant;

use super::Target;
use crate::business::store::FileStore;
use crate::business::store::index::ProjectIndex;
use crate::business::store::projection::ChangeSink;
use crate::domain::ProjectId;
use crate::error::CliError;

/// How long a project waits to be read again after its reload found another writer
/// holding the lock past the wait.
pub const RETRY: Duration = Duration::from_secs(1);

/// Queue the projects whose reload found another writer holding the lock. A writer letting go
/// changes no file, so no event would bring them back. A reload that is already queued keeps
/// its time.
pub(super) fn queue_retries(due: &mut HashMap<Target, Instant>, retries: Vec<ProjectId>) {
    let at = Instant::now() + RETRY;
    for id in retries {
        due.entry(Target::Project(id)).or_insert(at);
    }
}

/// Reload the ready targets and announce the changes the reload found. Returns the projects
/// to read again (see [`ProjectIndex::take_retries`]).
pub(super) fn apply(
    root: &Path,
    index: &RwLock<ProjectIndex>,
    changed: &ChangeSink,
    ready: &[Target],
) -> Vec<ProjectId> {
    // A canonical file save (including a direct TASK.md edit) may complete a
    // task. Reconcile before loading the version that clients will observe.
    let store = FileStore::open(root);
    let mut completions = Vec::new();
    if ready.contains(&Target::All) {
        match store.projects() {
            Ok(projects) => {
                for project in projects {
                    let result = store.auto_complete_project(&project.id, crate::clock::now());
                    completions.extend(completion_retry(&project.id, result));
                }
            }
            Err(error) => {
                eprintln!("automatic completion: the projects could not be read: {error}")
            }
        }
    } else {
        for target in ready {
            if let Target::Project(id) = target {
                let result = store.auto_complete_project(id, crate::clock::now());
                completions.extend(completion_retry(id, result));
            }
        }
    }

    let mut guard = index.write().unwrap_or_else(|e| e.into_inner());
    if ready.contains(&Target::All) {
        let _ = guard.reload_all(root);
    } else {
        for target in ready {
            if let Target::Project(id) = target {
                guard.reload_project(root, id);
            }
        }
    }
    let found = guard.take_changes();
    let mut retries = guard.take_retries();
    drop(guard);
    for set in found {
        changed.send(set);
    }
    for id in completions {
        if !retries.contains(&id) {
            retries.push(id);
        }
    }
    retries
}

/// Whether a project's automatic completion has to run again. Another writer holding the lock
/// past the wait changes no file when it lets go, so no event would bring the completion back:
/// the project is read again, like a reload that waited too long. Any other failure is logged;
/// the next change of the project's files tries again.
fn completion_retry(id: &ProjectId, result: Result<bool, CliError>) -> Option<ProjectId> {
    match result {
        Ok(_) => None,
        Err(CliError::DatabaseBusy) => Some(id.clone()),
        Err(error) => {
            eprintln!("automatic completion of project {id}: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_completion_that_waited_too_long_runs_again_and_others_do_not() {
        let id: ProjectId = "0123456789abcdef0123456789abcdef".parse().unwrap();
        assert_eq!(completion_retry(&id, Ok(true)), None);
        assert_eq!(
            completion_retry(&id, Err(CliError::DatabaseBusy)),
            Some(id.clone())
        );
        assert_eq!(
            completion_retry(&id, Err(CliError::TaskNotFound { id: 1 })),
            None
        );
    }
}
