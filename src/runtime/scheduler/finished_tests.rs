use rusqlite::Connection;

use super::SchedulerStore;
use crate::runtime::{RuntimeStore, WorkId};

struct Db {
    _root: tempfile::TempDir,
    scheduler: SchedulerStore,
    conn: Connection,
}

impl Db {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(crate::brand::DB_FILE);
        let store = RuntimeStore::open(&path).unwrap();
        Self {
            _root: root,
            scheduler: SchedulerStore::new(store),
            conn: Connection::open(&path).unwrap(),
        }
    }

    /// A card's work item that holds a session slot (a running dispatch), a workspace, and a
    /// worktree.
    fn live_run(&self, task: i64, path: &str) -> i64 {
        self.conn
            .execute(
                "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
                 VALUES ('demo', '/work', 'task', 'Card', 1, 'doing', 'executing')",
                [],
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
                "INSERT INTO scheduler_work (work_id, provider) VALUES (?1, 'claude_code')",
                [work],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO sessions (work_id, phase, provider)
                 VALUES (?1, 'execution', 'claude_code')",
                [work],
            )
            .unwrap();
        let session = self.conn.last_insert_rowid();
        self.attempt(session, 1, "running");
        let attempt = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT INTO scheduler_dispatches (attempt_id, work_id, state, pid, process_fingerprint)
                 VALUES (?1, ?2, 'running', 4242, 'fp')",
                [attempt, work],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO scheduler_workspaces (work_id, path, fingerprint) VALUES (?1, ?2, 'f')",
                rusqlite::params![work, path],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO scheduler_waiting (work_id) VALUES (?1)",
                [work],
            )
            .unwrap();
        work
    }

    fn attempt(&self, session: i64, epoch: i64, state: &str) {
        self.conn
            .execute(
                "INSERT INTO attempts (session_id, epoch, state, owner_token)
                 VALUES (?1, ?2, ?3, 't')",
                rusqlite::params![session, epoch, state],
            )
            .unwrap();
    }

    fn count(&self, sql: &str) -> i64 {
        self.conn.query_row(sql, [], |row| row.get(0)).unwrap()
    }
}

#[test]
fn the_work_of_a_finished_card_gives_back_its_slot_and_workspace() {
    let db = Db::new();
    let work = db.live_run(7, "/ws/a");
    let open = db.scheduler.open_card_works().unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].work_id, WorkId(work));
    assert_eq!(open[0].process, Some((4242, "fp".to_owned())));

    db.scheduler.finish_card_work(WorkId(work), 100).unwrap();

    assert_eq!(
        db.count("SELECT COUNT(*) FROM scheduler_dispatches WHERE state != 'released'"),
        0
    );
    assert_eq!(db.count("SELECT COUNT(*) FROM scheduler_workspaces"), 0);
    assert_eq!(db.count("SELECT COUNT(*) FROM scheduler_waiting"), 0);
    assert_eq!(
        db.count("SELECT COUNT(*) FROM attempts WHERE state = 'failed'"),
        1
    );
    assert_eq!(
        db.count("SELECT ended_at FROM board_runs WHERE work_id = 1"),
        100
    );
    assert!(db.scheduler.open_card_works().unwrap().is_empty());
}

#[test]
fn the_next_run_finds_the_workspace_of_a_dead_work_free() {
    let db = Db::new();
    let dead = db.live_run(1, "/ws/shared");
    db.scheduler.finish_card_work(WorkId(dead), 5).unwrap();
    let held = db.count("SELECT COUNT(*) FROM scheduler_workspaces WHERE path = '/ws/shared'");
    assert_eq!(held, 0);
}

#[test]
fn an_attempt_that_nothing_will_retry_fails_and_a_finished_works_reservation_goes() {
    let db = Db::new();
    // Superseded by a newer attempt of the same session.
    let old = db.live_run(1, "/ws/a");
    let session = db.count("SELECT id FROM sessions WHERE work_id = 1");
    db.conn
        .execute(
            "UPDATE attempts SET state = 'retry_wait' WHERE session_id = ?1",
            [session],
        )
        .unwrap();
    db.attempt(session, 2, "running");
    // Its work ran out of retries.
    let exhausted = db.live_run(2, "/ws/b");
    db.conn
        .execute(
            "UPDATE scheduler_work SET waiting_reason = 'retry_exhausted' WHERE work_id = ?1",
            [exhausted],
        )
        .unwrap();
    let exhausted_session = db.count(&format!(
        "SELECT id FROM sessions WHERE work_id = {exhausted}"
    ));
    db.conn
        .execute(
            "UPDATE attempts SET state = 'retry_wait' WHERE session_id = ?1",
            [exhausted_session],
        )
        .unwrap();
    // A finished work whose reservation was left behind.
    let finished = db.live_run(3, "/ws/c");
    db.conn
        .execute(
            "UPDATE work_items SET lane = 'done', phase = 'completed' WHERE id = ?1",
            [finished],
        )
        .unwrap();

    let changed = db.scheduler.tidy_stale_rows().unwrap();
    assert!(changed >= 3, "{changed}");
    assert_eq!(
        db.count(&format!(
            "SELECT COUNT(*) FROM attempts WHERE session_id = {session} AND state = 'failed'"
        )),
        1
    );
    assert_eq!(
        db.count(&format!(
            "SELECT COUNT(*) FROM attempts WHERE session_id = {exhausted_session} AND state = 'failed'"
        )),
        1
    );
    let reserved = db.count(&format!(
        "SELECT COUNT(*) FROM scheduler_workspaces WHERE work_id = {finished}"
    ));
    assert_eq!(reserved, 0);
    // A live work keeps its reservation.
    assert_eq!(
        db.count(&format!(
            "SELECT COUNT(*) FROM scheduler_workspaces WHERE work_id = {old}"
        )),
        1
    );
}

#[test]
fn the_end_of_an_earlier_run_leaves_the_worktree_a_later_run_of_the_card_holds() {
    let db = Db::new();
    let earlier = db.live_run(7, "/ws/a");
    let later = db.live_run(7, "/ws/a");
    db.conn
        .execute(
            "INSERT INTO board_worktrees (project_id, task_id, path, branch, base_ref, base_sha,
                    repo_root, mode, state, reason)
             VALUES ('demo', 7, '/wt/t7', 'agboard/t7', 'main', 'abc', '/repo', 'worktree',
                     'in_use', '')",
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
    let path = db.conn.path().unwrap().to_owned();
    let runtime = RuntimeStore::open(std::path::Path::new(&path)).unwrap();
    runtime
        .record_board_run_end(WorkId(earlier), 10, Some(0), &[])
        .unwrap();
    assert_eq!(state(), "in_use");
    db.scheduler.finish_card_work(WorkId(earlier), 11).unwrap();
    assert_eq!(state(), "in_use");
    assert!(!runtime.release_unheld_worktree("demo", 7).unwrap());
    db.scheduler.finish_card_work(WorkId(later), 12).unwrap();
    assert_eq!(state(), "ready");
}
