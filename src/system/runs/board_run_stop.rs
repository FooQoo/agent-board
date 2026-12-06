//! Stopping a run a person started from a card: the request is recorded first, so that the
//! end of the process is read as a stop and the run is never retried.

use rusqlite::{OptionalExtension, params};

use crate::system::{store::RuntimeError, store::RuntimeStore, store::WorkId};

impl RuntimeStore {
    /// Records that a person asked to stop the run of this work item. A work item that was
    /// not started from a board task has no row, so this does nothing for it.
    pub fn request_board_run_stop(&self, work_id: WorkId, at: i64) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_runs SET stopped_at = COALESCE(stopped_at, ?1) WHERE work_id = ?2",
                params![at, work_id.0],
            )?;
            Ok(())
        })
    }

    /// Whether a person asked to stop the run of this work item.
    pub fn board_run_stop_requested(&self, work_id: WorkId) -> Result<bool, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT stopped_at IS NOT NULL FROM board_runs WHERE work_id = ?1",
                    [work_id.0],
                    |row| row.get(0),
                )
                .optional()?
                .unwrap_or(false))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{store::NewWork, store::WorkKind};

    #[test]
    fn a_stop_request_is_kept_for_the_work_item_only() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuntimeStore::open(&dir.path().join(crate::brand::DB_FILE)).unwrap();
        let workspace = dir.path().join("ws");
        std::fs::create_dir(&workspace).unwrap();
        let make = |title: &str| {
            store
                .create_work(NewWork {
                    project_id: "p",
                    workspace: &workspace,
                    kind: WorkKind::Task,
                    parent_epic_id: None,
                    title,
                    rank: 1,
                })
                .unwrap()
                .id
        };
        let (a, b) = (make("a"), make("b"));
        store.link_board_run(a, "p", 1).unwrap();
        store.link_board_run(b, "p", 2).unwrap();
        assert!(!store.board_run_stop_requested(a).unwrap());
        store.request_board_run_stop(a, 10).unwrap();
        store.request_board_run_stop(a, 20).unwrap();
        assert!(store.board_run_stop_requested(a).unwrap());
        assert!(!store.board_run_stop_requested(b).unwrap());
        assert!(!store.board_run_stop_requested(WorkId(999)).unwrap());
    }
}
