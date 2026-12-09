//! The serve-side index of the shared files (ARCHITECTURE.md, "更新通知").
//!
//! The index keeps every project's content version and its last read. A
//! project's version is a SHA-256 over the relative paths and contents of its
//! canonical files, so a save with the same bytes leaves it unchanged, and an
//! unchanged version is never read again. A read during which the files changed
//! is not trusted to match its version, so the next reload reads them again even
//! when they are back to that version. A project that cannot be read keeps its
//! last good view next to the error.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use super::layout;
use super::projection::{
    self, ChangeSet, Facet, Projection, invalid_changes, project_change, ready_changes,
};
use super::reader::{self, ProjectSnapshot};
use crate::domain::ProjectId;
use crate::error::CliError;

/// What the index knows about one project.
#[derive(Debug)]
pub enum ProjectEntry {
    /// The project was read; its tasks may still carry problems.
    Ready {
        view: Arc<ProjectSnapshot>,
        version: String,
        /// The Summary projection of `view`.
        projection: Arc<Projection>,
    },
    /// The project's row could not be read. `last_good` keeps the previous read,
    /// so the screen can show it next to the error.
    Invalid {
        error: CliError,
        last_good: Option<Arc<ProjectSnapshot>>,
        version: String,
        /// The projection of `last_good`.
        projection: Option<Arc<Projection>>,
    },
}

impl ProjectEntry {
    pub fn version(&self) -> &str {
        match self {
            ProjectEntry::Ready { version, .. } | ProjectEntry::Invalid { version, .. } => version,
        }
    }

    /// The Summary projection of the read to show.
    pub fn projection(&self) -> Option<&Arc<Projection>> {
        match self {
            ProjectEntry::Ready { projection, .. } => Some(projection),
            ProjectEntry::Invalid { projection, .. } => projection.as_ref(),
        }
    }

    /// The read to show: the current one, or the last good one when invalid.
    pub fn last_good(&self) -> Option<&Arc<ProjectSnapshot>> {
        match self {
            ProjectEntry::Ready { view, .. } => Some(view),
            ProjectEntry::Invalid { last_good, .. } => last_good.as_ref(),
        }
    }
}

/// The index of every project in one shared folder.
#[derive(Debug, Default)]
pub struct ProjectIndex {
    entries: BTreeMap<ProjectId, ProjectEntry>,
    catalog_version: String,
    /// The changes found by the reloads since the last [`ProjectIndex::take_changes`].
    pending: Vec<ChangeSet>,
    /// The projects whose last reload found another writer holding the lock, so it read
    /// nothing. Nothing in the files may change when that writer lets go, so the reloader
    /// reads them again on its own.
    retry: BTreeSet<ProjectId>,
}

impl ProjectIndex {
    /// The catalog version: a hash of every project's ID and version. It
    /// changes when a project is added, removed, or its content changes.
    pub fn catalog_version(&self) -> &str {
        &self.catalog_version
    }

    /// The change sets that the reloads found since the last call, in the order they were found.
    /// The reloader announces them; a caller that only reloads may ignore them.
    pub fn take_changes(&mut self) -> Vec<ChangeSet> {
        std::mem::take(&mut self.pending)
    }

    /// The projects to read again because their last reload waited too long for another
    /// writer, since the last call. The reloader queues them.
    pub fn take_retries(&mut self) -> Vec<ProjectId> {
        std::mem::take(&mut self.retry).into_iter().collect()
    }

    pub fn entry(&self, id: &ProjectId) -> Option<&ProjectEntry> {
        self.entries.get(id)
    }

    /// Every project entry, in ID order.
    pub fn entries(&self) -> impl Iterator<Item = (&ProjectId, &ProjectEntry)> {
        self.entries.iter()
    }

    /// Read every project folder again. Returns whether the catalog version
    /// changed. A failure to list the projects leaves the index as it was.
    pub fn reload_all(&mut self, shared: &Path) -> Result<bool, CliError> {
        let ids = scan_ids(shared)?;
        let gone: Vec<ProjectId> = self
            .entries
            .keys()
            .filter(|id| !ids.contains(id))
            .cloned()
            .collect();
        for id in gone {
            self.entries.remove(&id);
            self.pending.push(project_change(&id, Facet::Deleted));
        }
        for id in &ids {
            self.reload_one(shared, id);
        }
        Ok(self.refresh_catalog())
    }

    /// Read one project folder again (or drop it when the folder is gone).
    /// Returns whether the catalog version changed.
    pub fn reload_project(&mut self, shared: &Path, id: &ProjectId) -> bool {
        self.reload_one(shared, id);
        self.refresh_catalog()
    }

    /// Recompute one project's entry from the files. A reload always reads them: the version only
    /// names the content, so it cannot tell a read that mixed two states from a clean one when the
    /// files are back at the version by the time it is checked. Reading again costs little, and a
    /// read that finds nothing new announces nothing.
    fn reload_one(&mut self, shared: &Path, id: &ProjectId) {
        self.reload_one_with(shared, id, reader::read_snapshot);
    }

    /// [`ProjectIndex::reload_one`] with the snapshot read by `read`.
    fn reload_one_with(
        &mut self,
        shared: &Path,
        id: &ProjectId,
        read: impl FnOnce(&Path, &ProjectId) -> Result<ProjectSnapshot, CliError>,
    ) {
        let dir = layout::project_dir(shared, id);
        if !dir.is_dir() {
            self.retry.remove(id);
            if self.entries.remove(id).is_some() {
                self.pending.push(project_change(id, Facet::Deleted));
            }
            return;
        }
        // Snapshot takes index→project lock order and recovers any pending pair
        // before computing the version. Hashing first could mistake an
        // interrupted journal for an unchanged project and skip recovery.
        let result = read(shared, id);
        // A writer that held the lock past the wait says nothing about the files: keep the
        // last read as it is, and read again soon. Only a project never read yet has nothing
        // to keep, and shows the error until the retry reads it.
        if matches!(result, Err(CliError::DatabaseBusy)) {
            self.retry.insert(id.clone());
            if self.entries.contains_key(id) {
                return;
            }
        } else {
            self.retry.remove(id);
        }
        let previous = self.entries.get(id);
        let last_good = previous.and_then(|entry| entry.last_good().cloned());
        let old_projection = previous.and_then(|entry| entry.projection().cloned());
        let was_invalid = matches!(previous, Some(ProjectEntry::Invalid { .. }));
        let previous_version = previous.map(|entry| entry.version().to_string());
        let (entry, changes) = match result {
            Ok(snapshot) => {
                let version = snapshot.version.clone();
                let projection = Arc::new(projection::project(shared, &snapshot));
                let changes = ready_changes(old_projection.as_deref(), &projection, was_invalid);
                (
                    ProjectEntry::Ready {
                        view: Arc::new(snapshot),
                        version,
                        projection,
                    },
                    changes,
                )
            }
            Err(error) => {
                let version = project_version(&dir);
                let unchanged =
                    was_invalid && previous_version.as_deref() == Some(version.as_str());
                // Nothing can be told about the files of a project that cannot be read:
                // every resource it had is changed in every facet.
                let changes = if unchanged {
                    Vec::new()
                } else {
                    invalid_changes(old_projection.as_deref(), was_invalid)
                };
                (
                    ProjectEntry::Invalid {
                        error,
                        last_good,
                        version,
                        projection: old_projection,
                    },
                    changes,
                )
            }
        };
        self.entries.insert(id.clone(), entry);
        if !changes.is_empty() {
            self.pending.push(ChangeSet {
                project_id: id.clone(),
                changes,
            });
        }
    }

    /// Recompute the catalog version and report whether it changed.
    fn refresh_catalog(&mut self) -> bool {
        let version = catalog_version_of(self.entries.iter().map(|(id, e)| (id, e.version())));
        let changed = version != self.catalog_version;
        self.catalog_version = version;
        changed
    }
}

pub(super) use super::versions::hex_prefix;
pub use super::versions::{catalog_version_of, project_version, scan_ids};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::store::FileStore;
    use crate::domain::{Actor, Assignee, NewTask};
    use chrono::{TimeZone, Utc};

    fn task_titles(index: &ProjectIndex, id: &ProjectId) -> Vec<String> {
        let view = index
            .entry(id)
            .and_then(ProjectEntry::last_good)
            .expect("a read");
        view.tasks.iter().map(|task| task.title.clone()).collect()
    }

    #[test]
    fn a_read_that_saw_the_files_change_is_replaced_when_they_are_back_before_the_read_returns() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let store = FileStore::open(&shared);
        let now = Utc.with_ymd_and_hms(2026, 10, 10, 1, 0, 0).unwrap();
        let id = store.create_project("Alpha", now).unwrap().id;
        let new_task = |title: &str| {
            NewTask {
            title: title.into(),
            description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nBody\n".into(),
            assignee: Assignee::Ai,
            actor: Actor::Human,
            draft: None,
        }
        };
        store.create_task(&id, new_task("First"), now).unwrap();
        let mut index = ProjectIndex::default();
        index.reload_all(&shared).unwrap();
        assert_eq!(task_titles(&index, &id), ["First"]);
        store.create_task(&id, new_task("Second"), now).unwrap();

        // The next read takes the version of both tasks. An editor then deletes the tasks folder
        // before the read gets to it, and writes the same files back before the read returns, so
        // that the files hash to the version again and nothing shows that the read was torn.
        let tasks = layout::tasks_dir(&layout::project_dir(&shared, &id));
        let kept = root.path().join("kept-tasks");
        index.reload_one_with(&shared, &id, |shared, id| {
            let version = project_version(&layout::project_dir(shared, id));
            std::fs::rename(&tasks, &kept).unwrap();
            let mut torn = reader::read_snapshot(shared, id)?;
            torn.version = version;
            std::fs::rename(&kept, &tasks).unwrap();
            Ok(torn)
        });
        assert!(task_titles(&index, &id).is_empty());

        // The files are back at the version of the torn read, and the next reload still reads them.
        index.reload_project(&shared, &id);
        assert_eq!(task_titles(&index, &id), ["First", "Second"]);
    }

    fn new_task(title: &str) -> NewTask {
        NewTask {
            title: title.into(),
            description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nBody\n".into(),
            assignee: Assignee::Ai,
            actor: Actor::Human,
            draft: None,
        }
    }

    #[test]
    fn a_reload_that_waited_too_long_for_a_writer_keeps_the_last_read_and_is_read_again() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let store = FileStore::open(&shared);
        let now = Utc.with_ymd_and_hms(2026, 10, 10, 1, 0, 0).unwrap();
        let id = store.create_project("Alpha", now).unwrap().id;
        store.create_task(&id, new_task("First"), now).unwrap();
        let mut index = ProjectIndex::default();
        index.reload_all(&shared).unwrap();
        index.take_changes();
        let version = index.entry(&id).unwrap().version().to_string();
        store.create_task(&id, new_task("Second"), now).unwrap();

        index.reload_one_with(&shared, &id, |_, _| Err(CliError::DatabaseBusy));

        let entry = index.entry(&id).unwrap();
        assert!(matches!(entry, ProjectEntry::Ready { .. }));
        assert_eq!(entry.version(), version);
        assert_eq!(task_titles(&index, &id), ["First"]);
        assert!(index.take_changes().is_empty());
        assert_eq!(index.take_retries(), std::slice::from_ref(&id));
        assert!(index.take_retries().is_empty());

        // The retry reads the files the writer left.
        index.reload_project(&shared, &id);
        assert_eq!(task_titles(&index, &id), ["First", "Second"]);
        assert!(!index.take_changes().is_empty());
        assert!(index.take_retries().is_empty());
    }

    #[test]
    fn a_project_never_read_shows_the_busy_error_until_the_retry_reads_it() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let store = FileStore::open(&shared);
        let now = Utc.with_ymd_and_hms(2026, 10, 10, 1, 0, 0).unwrap();
        let id = store.create_project("Alpha", now).unwrap().id;
        let mut index = ProjectIndex::default();

        index.reload_one_with(&shared, &id, |_, _| Err(CliError::DatabaseBusy));
        assert!(matches!(
            index.entry(&id),
            Some(ProjectEntry::Invalid {
                error: CliError::DatabaseBusy,
                ..
            })
        ));
        assert_eq!(index.take_retries(), std::slice::from_ref(&id));

        index.reload_project(&shared, &id);
        assert!(matches!(index.entry(&id), Some(ProjectEntry::Ready { .. })));
    }

    #[test]
    fn a_defective_project_is_still_shown_as_defective_and_not_retried() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let store = FileStore::open(&shared);
        let now = Utc.with_ymd_and_hms(2026, 10, 10, 1, 0, 0).unwrap();
        let id = store.create_project("Alpha", now).unwrap().id;
        let mut index = ProjectIndex::default();
        index.reload_all(&shared).unwrap();
        index.take_changes();

        // A name with spaces around it fails the project checks.
        crate::foundation::database::write(&layout::database_file(&shared), |tx| {
            tx.execute(
                "UPDATE board_projects SET name = ' Alpha ' WHERE id = ?1",
                [id.as_str()],
            )
            .map(drop)
            .map_err(crate::foundation::database::DatabaseError::from)
        })
        .unwrap();
        index.reload_project(&shared, &id);

        let entry = index.entry(&id).unwrap();
        assert!(matches!(entry, ProjectEntry::Invalid { .. }));
        assert!(entry.last_good().is_some());
        assert!(!index.take_changes().is_empty());
        assert!(index.take_retries().is_empty());

        // A busy read of a defective project leaves it defective, and is read again.
        index.reload_one_with(&shared, &id, |_, _| Err(CliError::DatabaseBusy));
        assert!(matches!(
            index.entry(&id),
            Some(ProjectEntry::Invalid { error, .. }) if !matches!(error, CliError::DatabaseBusy)
        ));
        assert_eq!(index.take_retries(), [id]);
    }
}
