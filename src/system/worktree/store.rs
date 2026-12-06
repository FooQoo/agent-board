//! The `board_worktrees` rows. Each call is one short transaction; git never runs inside one.

use std::path::PathBuf;

use rusqlite::{OptionalExtension, Row, params};

use super::{Mode, State, Worktree};
use crate::system::{store::RuntimeError, store::RuntimeStore};

const SELECT: &str = "SELECT project_id, task_id, path, branch, base_ref, base_sha, repo_root,
                             mode, state, reason, created_at, retained_until,
                             setup_exit, setup_log
                      FROM board_worktrees";

fn read(row: &Row<'_>) -> rusqlite::Result<Worktree> {
    let mode: String = row.get(7)?;
    let state: String = row.get(8)?;
    Ok(Worktree {
        project_id: row.get(0)?,
        task_id: row.get(1)?,
        path: PathBuf::from(row.get::<_, String>(2)?),
        branch: row.get(3)?,
        base_ref: row.get(4)?,
        base_sha: row.get(5)?,
        repo_root: PathBuf::from(row.get::<_, String>(6)?),
        mode: Mode::parse(&mode),
        state: State::parse(&state),
        reason: row.get(9)?,
        created_at: row.get(10)?,
        retained_until: row.get(11)?,
        setup_exit: row.get(12)?,
        setup_log: row.get(13)?,
    })
}

impl RuntimeStore {
    /// The worktree row of one card.
    pub fn worktree_of(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<Option<Worktree>, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    &format!("{SELECT} WHERE project_id = ?1 AND task_id = ?2"),
                    params![project_id, task_id],
                    read,
                )
                .optional()?)
        })
    }

    /// Every worktree row, in the order the cards were given a worktree.
    pub fn worktrees(&self) -> Result<Vec<Worktree>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(&format!("{SELECT} ORDER BY created_at, task_id"))?;
            let rows = statement.query_map([], read)?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
    }

    /// Writes the row of a card, replacing a finished or failed earlier one.
    pub(super) fn put_worktree(&self, row: &Worktree) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "INSERT INTO board_worktrees (project_id, task_id, path, branch, base_ref,
                        base_sha, repo_root, mode, state, reason, retained_until)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT (project_id, task_id) DO UPDATE SET
                    path = excluded.path, branch = excluded.branch,
                    base_ref = excluded.base_ref, base_sha = excluded.base_sha,
                    repo_root = excluded.repo_root, mode = excluded.mode,
                    state = excluded.state, reason = excluded.reason,
                    retained_until = excluded.retained_until,
                    created_at = CAST(strftime('%s', 'now') AS INTEGER)",
                params![
                    row.project_id,
                    row.task_id,
                    row.path.to_string_lossy(),
                    row.branch,
                    row.base_ref,
                    row.base_sha,
                    row.repo_root.to_string_lossy(),
                    row.mode.as_str(),
                    row.state.as_str(),
                    row.reason,
                    row.retained_until,
                ],
            )?;
            Ok(())
        })
    }

    /// Moves a card's worktree to another state, with the note that says why (empty for none)
    /// and, for a retained one, when it is removed.
    pub fn set_worktree_note(
        &self,
        project_id: &str,
        task_id: i64,
        state: State,
        note: &str,
        retained_until: Option<i64>,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_worktrees SET state = ?3, reason = ?4, retained_until = ?5
                 WHERE project_id = ?1 AND task_id = ?2 AND mode = 'worktree'",
                params![project_id, task_id, state.as_str(), note, retained_until],
            )?;
            Ok(())
        })
    }

    /// Moves a card's worktree to another state.
    pub fn set_worktree_state(
        &self,
        project_id: &str,
        task_id: i64,
        state: State,
        retained_until: Option<i64>,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            let changed = tx.execute(
                "UPDATE board_worktrees SET state = ?3, retained_until = ?4
                 WHERE project_id = ?1 AND task_id = ?2",
                params![project_id, task_id, state.as_str(), retained_until],
            )?;
            if changed == 0 {
                return Err(RuntimeError::NotFound("worktree"));
            }
            Ok(())
        })
    }
}
