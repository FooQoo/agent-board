//! The run of an epic (see `epic_session.sql`), and giving up a failed board run.
//!
//! An epic owns its run. The run goes by a key, a negative number allocated once per epic, in
//! the tables that key a run by a card number, so no card's change (done, moved, archived)
//! touches the run, its worktree, or its logs.

use rusqlite::{OptionalExtension, params};

use super::{RapError, RapStore};

/// What is stored of one epic's run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicRunRow {
    pub epic_id: String,
    /// The number the epic's run goes by in `board_runs` and `board_worktrees`; always negative.
    pub run_key: i64,
    pub updated_at: i64,
}

/// Whether a card number is the key of an epic's run.
pub fn is_run_key(task_id: i64) -> bool {
    task_id < 0
}

impl RapStore {
    /// The stored run of an epic; `None` when it never ran.
    pub fn epic_run(&self, project: &str, epic: &str) -> Result<Option<EpicRunRow>, RapError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT epic_id, run_key, updated_at FROM epic_runs
                     WHERE project_id = ?1 AND epic_id = ?2",
                    params![project, epic],
                    |row| {
                        Ok(EpicRunRow {
                            epic_id: row.get(0)?,
                            run_key: row.get(1)?,
                            updated_at: row.get(2)?,
                        })
                    },
                )
                .optional()?)
        })
    }

    /// The key of an epic's run, given on the first call and the same afterwards.
    pub fn epic_run_key(&self, project: &str, epic: &str, now: i64) -> Result<i64, RapError> {
        self.write(|tx| {
            tx.execute(
                "INSERT INTO epic_runs (project_id, epic_id, run_key, updated_at)
                 VALUES (?1, ?2, (SELECT COALESCE(MIN(run_key), 0) - 1 FROM epic_runs), ?3)
                 ON CONFLICT (project_id, epic_id) DO UPDATE SET updated_at = ?3",
                params![project, epic, now],
            )?;
            Ok(tx.query_row(
                "SELECT run_key FROM epic_runs WHERE project_id = ?1 AND epic_id = ?2",
                params![project, epic],
                |row| row.get(0),
            )?)
        })
    }

    /// The epic whose run goes by `run_key`.
    pub fn epic_of_run_key(&self, project: &str, run_key: i64) -> Result<Option<String>, RapError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT epic_id FROM epic_runs WHERE project_id = ?1 AND run_key = ?2",
                    params![project, run_key],
                    |row| row.get(0),
                )
                .optional()?)
        })
    }

    /// Every epic that has run, with its project.
    pub fn epic_runs(&self) -> Result<Vec<(String, EpicRunRow)>, RapError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT project_id, epic_id, run_key, updated_at FROM epic_runs
                 ORDER BY project_id, epic_id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    EpicRunRow {
                        epic_id: row.get(1)?,
                        run_key: row.get(2)?,
                        updated_at: row.get(3)?,
                    },
                ))
            })?;
            Ok(rows.collect::<Result<_, _>>()?)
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
    fn an_epic_keeps_one_negative_key_and_each_epic_has_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let store = RapStore::open(&dir.path().join("rap.db")).unwrap();
        assert_eq!(store.epic_run("p", "E").unwrap(), None);
        let first = store.epic_run_key("p", "E", 11).unwrap();
        assert!(is_run_key(first));
        assert_eq!(store.epic_run_key("p", "E", 12).unwrap(), first);
        let row = store.epic_run("p", "E").unwrap().unwrap();
        assert_eq!((row.run_key, row.updated_at), (first, 12));
        let second = store.epic_run_key("p", "F", 13).unwrap();
        assert_ne!(first, second);
        assert!(is_run_key(second));
        assert_eq!(
            store.epic_of_run_key("p", second).unwrap().as_deref(),
            Some("F")
        );
        assert_eq!(store.epic_of_run_key("p", 5).unwrap(), None);
        assert_eq!(store.epic_runs().unwrap().len(), 2);
    }
}
