//! The allocation and every release of the slot, the reservation, and the worktree.

use rusqlite::Connection;

use super::reservation::{self, Reservation};
use super::slot::{self, Slot};
use super::worktree::{self, Worktree};
use crate::runtime::{AttemptId, RuntimeStore, WorkId};

struct Db {
    _root: tempfile::TempDir,
    conn: Connection,
}

impl Db {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(crate::brand::DB_FILE);
        RuntimeStore::open(&path).unwrap();
        Self {
            conn: Connection::open(&path).unwrap(),
            _root: root,
        }
    }

    /// A work item of card `task` with one session; returns the work and the session.
    fn work(&self, task: i64, lane: &str, phase: &str) -> (WorkId, i64) {
        self.conn
            .execute(
                "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
                 VALUES ('demo', '/work', 'task', 'Card', 1, ?1, ?2)",
                [lane, phase],
            )
            .unwrap();
        let work = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (?1, 'demo', ?2)",
                [work, task],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO sessions (work_id, phase, provider)
                 VALUES (?1, 'execution', 'claude_code')",
                [work],
            )
            .unwrap();
        (WorkId(work), self.conn.last_insert_rowid())
    }

    fn attempt(&self, session: i64, epoch: i64, state: &str) -> AttemptId {
        self.conn
            .execute(
                "INSERT INTO attempts (session_id, epoch, state, owner_token)
                 VALUES (?1, ?2, ?3, 't')",
                rusqlite::params![session, epoch, state],
            )
            .unwrap();
        AttemptId(self.conn.last_insert_rowid())
    }

    fn count(&self, sql: &str) -> i64 {
        self.conn.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn set_dispatch(&self, attempt: AttemptId, state: &str) {
        self.conn
            .execute(
                "UPDATE scheduler_dispatches SET state = ?1 WHERE attempt_id = ?2",
                rusqlite::params![state, attempt.0],
            )
            .unwrap();
    }
}

#[test]
fn a_slot_is_released_once_and_only_from_the_state_its_release_names() {
    let db = Db::new();
    let (work, session) = db.work(1, "doing", "executing");
    let attempt = db.attempt(session, 1, "starting");
    slot::allocate(&db.conn, attempt, work, Some("A-1")).unwrap();
    assert_eq!(
        db.count("SELECT COUNT(*) FROM scheduler_dispatches WHERE agent_id = 'A-1' AND state = 'reserved'"),
        1
    );
    // A reserved slot is not a stopped one.
    let stopped = Slot::Stopped { attempt, work };
    assert_eq!(slot::release(&db.conn, stopped).unwrap(), 0);
    db.set_dispatch(attempt, "running");
    let unstarted = Slot::Unstarted { attempt, work };
    assert_eq!(slot::release(&db.conn, unstarted).unwrap(), 0);
    assert_eq!(slot::release(&db.conn, stopped).unwrap(), 1);
    // Released already: a second release is a stale claim.
    assert_eq!(slot::release(&db.conn, stopped).unwrap(), 0);
    assert_eq!(slot::release(&db.conn, Slot::Work(work)).unwrap(), 0);
}

#[test]
fn the_slot_of_a_finished_work_is_released_whatever_its_state() {
    let db = Db::new();
    let (work, session) = db.work(1, "doing", "executing");
    let attempt = db.attempt(session, 1, "starting");
    slot::allocate(&db.conn, attempt, work, None).unwrap();
    assert_eq!(slot::release(&db.conn, Slot::Work(work)).unwrap(), 1);
    assert_eq!(
        db.count("SELECT COUNT(*) FROM scheduler_dispatches WHERE state != 'released'"),
        0
    );
}

#[test]
fn a_reservation_stays_with_its_work_and_goes_when_the_work_lets_it_go() {
    let db = Db::new();
    let (work, session) = db.work(1, "doing", "executing");
    reservation::allocate(&db.conn, work, "/ws/a", "f1").unwrap();
    // A later attempt of the same work keeps the reservation it already holds.
    reservation::allocate(&db.conn, work, "/ws/b", "f2").unwrap();
    assert_eq!(
        db.count("SELECT COUNT(*) FROM scheduler_workspaces WHERE path = '/ws/a'"),
        1
    );

    // An earlier attempt that waits to be retried may have written to the folder: the claim
    // of a new attempt that is given back passes the reservation on.
    let waiting = db.attempt(session, 1, "retry_wait");
    slot::allocate(&db.conn, waiting, work, None).unwrap();
    db.set_dispatch(waiting, "released");
    let given_back = db.attempt(session, 2, "retry_wait");
    let unclaimed = Reservation::Unclaimed {
        work,
        attempt: given_back,
    };
    assert_eq!(reservation::release(&db.conn, unclaimed).unwrap(), 0);
    db.conn
        .execute(
            "UPDATE attempts SET state = 'failed' WHERE id = ?1",
            [waiting.0],
        )
        .unwrap();
    assert_eq!(reservation::release(&db.conn, unclaimed).unwrap(), 1);

    reservation::allocate(&db.conn, work, "/ws/a", "f1").unwrap();
    assert_eq!(
        reservation::release(&db.conn, Reservation::Work(work)).unwrap(),
        1
    );
}

#[test]
fn the_reservations_of_finished_work_go_and_live_work_keeps_its_own() {
    let db = Db::new();
    let (live, _) = db.work(1, "doing", "executing");
    let (done, _) = db.work(2, "done", "completed");
    let (canceled, _) = db.work(3, "canceled", "canceled");
    for (work, path) in [(live, "/a"), (done, "/b"), (canceled, "/c")] {
        reservation::allocate(&db.conn, work, path, "f").unwrap();
    }
    assert_eq!(
        reservation::release(&db.conn, Reservation::Finished).unwrap(),
        2
    );
    assert_eq!(db.count("SELECT COUNT(*) FROM scheduler_workspaces"), 1);
    assert_eq!(
        reservation::release(&db.conn, Reservation::IdlePlanning).unwrap(),
        0,
        "an execution keeps its reservation"
    );
}

#[test]
fn a_worktree_is_in_use_while_a_run_of_its_card_holds_it() {
    let db = Db::new();
    db.conn
        .execute(
            "INSERT INTO board_worktrees (project_id, task_id, path, branch, base_ref, base_sha,
                    repo_root, mode, state, reason)
             VALUES ('demo', 7, '/wt/t7', 'agboard/t7', 'main', 'abc', '/repo', 'worktree',
                     'ready', '')",
            [],
        )
        .unwrap();
    let state = || -> String {
        db.conn
            .query_row(
                "SELECT state FROM board_worktrees WHERE task_id = 7",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    let (run, _) = db.work(7, "doing", "verifying");
    worktree::allocate(&db.conn, "demo", 7).unwrap();
    assert_eq!(state(), "in_use");
    assert_eq!(
        worktree::release(&db.conn, Worktree::After(run)).unwrap(),
        1
    );
    assert_eq!(state(), "ready");
    // A run that was not started from a card releases nothing.
    assert_eq!(
        worktree::release(&db.conn, Worktree::After(WorkId(999))).unwrap(),
        0
    );
    worktree::allocate(&db.conn, "demo", 7).unwrap();
    let unheld = Worktree::Unheld {
        project_id: "demo",
        task_id: 7,
    };
    assert_eq!(worktree::release(&db.conn, unheld).unwrap(), 1);
}
