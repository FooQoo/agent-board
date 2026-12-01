//! The stored state of an epic's run (see `epic_runs.sql`), and giving up a failed board run.

use rusqlite::{OptionalExtension, params};

use super::{RapError, RapStore};

/// What is stored of one epic's run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicRunRow {
    /// The card whose board run holds the epic's parent session, once the epic has run.
    pub anchor_task_id: Option<i64>,
    pub updated_at: i64,
}

impl RapStore {
    /// The stored run state of an epic; `None` when it never ran.
    pub fn epic_run(&self, project: &str, epic: &str) -> Result<Option<EpicRunRow>, RapError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT anchor_task_id, updated_at FROM epic_runs
                     WHERE project_id = ?1 AND epic_id = ?2",
                    params![project, epic],
                    |row| {
                        Ok(EpicRunRow {
                            anchor_task_id: row.get(0)?,
                            updated_at: row.get(1)?,
                        })
                    },
                )
                .optional()?)
        })
    }

    /// Records the card whose board run holds the epic's parent session.
    pub fn set_epic_run_anchor(
        &self,
        project: &str,
        epic: &str,
        anchor: i64,
        now: i64,
    ) -> Result<(), RapError> {
        self.write(|tx| {
            tx.execute(
                "INSERT INTO epic_runs (project_id, epic_id, anchor_task_id, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (project_id, epic_id) DO UPDATE SET
                   anchor_task_id = ?3, updated_at = ?4",
                params![project, epic, anchor, now],
            )?;
            Ok(())
        })
    }

    /// Gives up a run that failed and waits to be retried: the work item is canceled and its
    /// workspace reservation released, so the failure is final and the card can be started
    /// again. A work item that is done or already canceled is left as it is.
    pub fn cancel_failed_board_run(&self, work_id: i64) -> Result<(), RapError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE work_items SET lane = 'canceled', phase = 'canceled',
                     version = version + 1
                 WHERE id = ?1 AND lane NOT IN ('done', 'canceled')",
                [work_id],
            )?;
            tx.execute(
                "DELETE FROM scheduler_workspaces WHERE work_id = ?1",
                [work_id],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anchor_is_stored_and_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let store = RapStore::open(&dir.path().join("rap.db")).unwrap();
        assert_eq!(store.epic_run("p", "E").unwrap(), None);
        store.set_epic_run_anchor("p", "E", 7, 11).unwrap();
        let row = store.epic_run("p", "E").unwrap().unwrap();
        assert_eq!((row.anchor_task_id, row.updated_at), (Some(7), 11));
        store.set_epic_run_anchor("p", "E", 9, 12).unwrap();
        let row = store.epic_run("p", "E").unwrap().unwrap();
        assert_eq!((row.anchor_task_id, row.updated_at), (Some(9), 12));
    }
}
