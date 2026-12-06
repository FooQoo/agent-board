//! The run of an epic (see `epic_session.sql`), and giving up a failed board run.
//!
//! An epic owns its run. The run goes by a key, a negative number allocated once per epic, in
//! the tables that key a run by a card number, so no card's change (done, moved, archived)
//! touches the run, its worktree, or its logs.

use rusqlite::{OptionalExtension, params};

use crate::system::{store::RuntimeError, store::RuntimeStore};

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

impl RuntimeStore {
    /// The stored run of an epic; `None` when it never ran.
    pub fn epic_run(&self, project: &str, epic: &str) -> Result<Option<EpicRunRow>, RuntimeError> {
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
    pub fn epic_run_key(&self, project: &str, epic: &str, now: i64) -> Result<i64, RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "INSERT INTO epic_runs (project_id, epic_id, run_key, updated_at)
                 VALUES (?1, ?2, (SELECT MIN(COALESCE(MIN(run_key), 0),
                                              COALESCE((SELECT MIN(task_id) FROM board_runs), 0),
                                              COALESCE((SELECT MIN(task_id) FROM board_worktrees), 0))
                                  - 1 FROM epic_runs), ?3)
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
    pub fn epic_of_run_key(
        &self,
        project: &str,
        run_key: i64,
    ) -> Result<Option<String>, RuntimeError> {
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

    /// The runs the epics of a project have, one row per epic that ever started one.
    pub fn epic_runs_of(&self, project: &str) -> Result<Vec<EpicRunRow>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT epic_id, run_key, updated_at FROM epic_runs WHERE project_id = ?1",
            )?;
            let rows = statement
                .query_map([project], |row| {
                    Ok(EpicRunRow {
                        epic_id: row.get(0)?,
                        run_key: row.get(1)?,
                        updated_at: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Every stored epic run, each with its project.
    pub fn all_epic_runs(&self) -> Result<Vec<(String, EpicRunRow)>, RuntimeError> {
        self.read(|conn| {
            let mut statement =
                conn.prepare("SELECT project_id, epic_id, run_key, updated_at FROM epic_runs")?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        EpicRunRow {
                            epic_id: row.get(1)?,
                            run_key: row.get(2)?,
                            updated_at: row.get(3)?,
                        },
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Lets go of the key of an epic and of what the recovery counted for it. The key is not
    /// given to another epic while anything of it is left (a new key is below every key a run
    /// or a worktree still holds, and the removed worktree of an epic's run keeps its row, so
    /// its branch name is never made again; see `cleanup::purge`), so an epic created later with
    /// the same ID starts clean; what the old key left in `board_runs` and `board_worktrees` has
    /// no epic any more and is finished by the sweeps that follow.
    pub fn release_epic_run(&self, project: &str, epic: &str) -> Result<(), RuntimeError> {
        self.write(|tx| {
            let key: Option<i64> = tx
                .query_row(
                    "SELECT run_key FROM epic_runs WHERE project_id = ?1 AND epic_id = ?2",
                    params![project, epic],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(key) = key else {
                return Ok(());
            };
            tx.execute(
                "DELETE FROM board_recovery WHERE project_id = ?1 AND owner = ?2",
                params![project, format!("epic:{key}")],
            )?;
            tx.execute(
                "DELETE FROM epic_runs WHERE project_id = ?1 AND epic_id = ?2",
                params![project, epic],
            )?;
            Ok(())
        })
    }
}

/// Let go of the run of an epic deleted from the command line, as the screen does with the
/// server's own store: through [`RuntimeStore::release_epic_run`]. The database is only checked
/// to be this board's at this build's version, never made or tidied ([`RuntimeStore::open`]
/// tidies the server's document files), so this is safe while a server runs. A board that never
/// opened its database has no run to let go of; a failure is left to the run-state sweep, which
/// lets go of the run of a deleted epic too.
pub fn release_deleted_epic_run(
    shared: &std::path::Path,
    project: &str,
    epic: &str,
) -> Result<(), RuntimeError> {
    let database = crate::system::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    if !database.is_file() {
        return Ok(());
    }
    let store = RuntimeStore { database };
    let connection = store.connect()?;
    let application_id: i64 =
        connection.pragma_query_value(None, "application_id", |r| r.get(0))?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if application_id != crate::system::store::APPLICATION_ID {
        return Err(RuntimeError::ForeignDatabase);
    }
    if version != crate::system::store::SCHEMA_VERSION {
        return Err(RuntimeError::UnsupportedSchema(version));
    }
    store.release_epic_run(project, epic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_epic_keeps_one_negative_key_and_each_epic_has_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuntimeStore::open(&dir.path().join(crate::brand::DB_FILE)).unwrap();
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
        assert_eq!(store.epic_runs_of("p").unwrap().len(), 2);
    }

    #[test]
    fn a_released_key_is_never_given_to_a_new_epic_and_its_ledger_goes() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuntimeStore::open(&dir.path().join(crate::brand::DB_FILE)).unwrap();
        let first = store.epic_run_key("p", "E", 1).unwrap();
        let owner = crate::system::runs::RunOwner::Epic(first);
        store
            .record_recovery("p", &owner, "failed", 1, 0, None)
            .unwrap();
        store.release_epic_run("p", "E").unwrap();
        assert_eq!(store.epic_run("p", "E").unwrap(), None);
        assert_eq!(store.epic_of_run_key("p", first).unwrap(), None);
        assert!(store.recovery_rows("p", &owner).unwrap().is_empty());
        store.release_epic_run("p", "NOPE").unwrap();
    }

    #[test]
    fn a_key_is_in_use_while_its_work_is_open_or_its_worktree_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuntimeStore::open(&dir.path().join(crate::brand::DB_FILE)).unwrap();
        let key = store.epic_run_key("p", "E", 1).unwrap();
        assert!(!store.run_key_in_use("p", key).unwrap());
        let ws = dir.path().join("ws");
        std::fs::create_dir(&ws).unwrap();
        let work = store
            .create_work(crate::system::store::NewWork {
                project_id: "p",
                workspace: &ws,
                kind: crate::system::store::WorkKind::Task,
                parent_epic_id: None,
                title: "Epic",
                rank: 1,
            })
            .unwrap()
            .id;
        store.link_board_run(work, "p", key).unwrap();
        assert!(store.run_key_in_use("p", key).unwrap());
        let conn = rusqlite::Connection::open(dir.path().join(crate::brand::DB_FILE)).unwrap();
        conn.execute(
            "UPDATE work_items SET lane = 'done', phase = 'completed'",
            [],
        )
        .unwrap();
        assert!(!store.run_key_in_use("p", key).unwrap());
        let worktree = |state: &str| {
            conn.execute("DELETE FROM board_worktrees", []).unwrap();
            conn.execute(
                "INSERT INTO board_worktrees (project_id, task_id, path, branch, base_ref,
                        base_sha, repo_root, mode, state, reason)
                 VALUES ('p', ?1, '/wt', 'b', 'main', 'abc', '/repo', 'worktree', ?2, '')",
                params![key, state],
            )
            .unwrap();
        };
        worktree("retained");
        assert!(store.run_key_in_use("p", key).unwrap());
        worktree("removed");
        assert!(!store.run_key_in_use("p", key).unwrap());
        assert_eq!(store.all_epic_runs().unwrap().len(), 1);
    }
}
