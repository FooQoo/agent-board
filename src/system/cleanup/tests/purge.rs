//! The rows of a deleted owner's runs go once nothing of them is left to end.

use super::*;

impl Fx {
    fn rows(&self, table: &str) -> i64 {
        self.conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    fn purge(&self, task: i64) -> bool {
        self.host
            .store
            .purge_owner_rows(self.project.as_str(), task)
            .unwrap()
    }
}

#[test]
fn a_deleted_cards_rows_go_once_its_run_and_worktree_are_done_with() {
    let fx = fx();
    let claim = fx.claimed(1);
    let work = claim.work_id;
    fx.worktree();
    let owners = fx.host.store.owners_with_rows().unwrap();
    assert_eq!(owners.len(), 1);
    assert_eq!(owners[0].task_id, fx.task);

    // A run that holds a slot, and then a worktree that is still there, keep everything.
    assert!(!fx.purge(fx.task));
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'released' WHERE work_id = ?1",
            [work.0],
        )
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Deleted), Ended::Released);
    assert!(!fx.purge(fx.task), "the worktree is still there");

    fx.conn
        .execute("UPDATE board_worktrees SET state = 'removed'", [])
        .unwrap();
    assert!(fx.purge(fx.task));
    for table in [
        "board_runs",
        "board_worktrees",
        "sessions",
        "attempts",
        "scheduler_dispatches",
        "scheduler_work",
        "scheduler_workspaces",
    ] {
        assert_eq!(fx.rows(table), 0, "{table}");
    }
    // The closed work item stays with its stored contract, which can never be deleted.
    assert_eq!(fx.rows("work_items"), 1);
    assert!(fx.host.store.owners_with_rows().unwrap().is_empty());
}

#[test]
fn the_removed_worktree_of_an_epics_run_keeps_its_row() {
    let fx = fx();
    let key = fx
        .host
        .store
        .epic_run_key(fx.project.as_str(), "RUN", 1)
        .unwrap();
    fx.conn
        .execute(
            "INSERT INTO board_worktrees (project_id, task_id, path, branch, base_ref, base_sha,
                    repo_root, mode, state, reason)
             VALUES (?1, ?2, '/wt/e', 'agboard/e1-run', 'main', 'abc', '/repo', 'worktree',
                     'removed', '')",
            rusqlite::params![fx.project.as_str(), key],
        )
        .unwrap();
    assert!(fx.host.store.owners_with_rows().unwrap().is_empty());
    assert!(fx.purge(key));
    assert_eq!(fx.rows("board_worktrees"), 1);
    // So the key is never given to another epic.
    fx.host
        .store
        .release_epic_run(fx.project.as_str(), "RUN")
        .unwrap();
    let next = fx
        .host
        .store
        .epic_run_key(fx.project.as_str(), "OTHER", 2)
        .unwrap();
    assert!(next < key, "{next} {key}");
}
