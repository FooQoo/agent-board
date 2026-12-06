//! One reload of the targets that are due, and the projects it has to read again.

use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;
use std::time::Duration;

use tokio::time::Instant;

use super::Target;
use crate::domain::ProjectId;
use crate::business::store::FileStore;
use crate::business::store::index::ProjectIndex;
use crate::business::store::projection::ChangeSink;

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
    if ready.contains(&Target::All) {
        if let Ok(projects) = store.projects() {
            for project in projects {
                let _ = store.auto_complete_project(&project.id, crate::clock::now());
            }
        }
    } else {
        for target in ready {
            if let Target::Project(id) = target {
                let _ = store.auto_complete_project(id, crate::clock::now());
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
    let retries = guard.take_retries();
    drop(guard);
    for set in found {
        changed.send(set);
    }
    retries
}
