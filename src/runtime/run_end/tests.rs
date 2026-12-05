use std::sync::Arc;

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::Connection;

use super::{Ended, RunEnd};
use crate::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use crate::file_store::{AgentRoles, FileStore};
use crate::runtime::resources::RunConnections;
use crate::runtime::scheduler::{Claim, Provider};
use crate::runtime::{NewWork, RunOwner, RuntimeHost, WorkId, WorkKind};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 5, 9, 0, 0).unwrap()
}

struct Fx {
    root: tempfile::TempDir,
    shared: std::path::PathBuf,
    files: FileStore,
    host: Arc<RuntimeHost>,
    conn: Connection,
    project: ProjectId,
    task: i64,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let files = FileStore::open(&shared);
    let project = files.create_project("Alpha", t0()).unwrap().id;
    files
        .register_agent(
            &project,
            "Screen",
            AgentRoles::BOTH,
            Some("claude-code"),
            t0(),
        )
        .unwrap();
    let task = files
        .create_task(
            &project,
            NewTask {
                title: "work".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t0(),
        )
        .unwrap()
        .id;
    files
        .move_work_task_for_user(
            &project,
            task,
            Column::Todo,
            ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            t0(),
        )
        .unwrap();
    let db = root.path().join(crate::brand::DB_FILE);
    let host = RuntimeHost::open(&db, &shared).unwrap();
    let conn = Connection::open(&db).unwrap();
    Fx {
        root,
        shared,
        files,
        host,
        conn,
        project,
        task,
    }
}

impl Fx {
    /// A run of the card that waits for a free slot.
    fn queued(&self, rank: i64) -> WorkId {
        let ws = self.root.path().join(format!("ws{rank}"));
        std::fs::create_dir_all(&ws).unwrap();
        let store = &self.host.store;
        let work = store
            .create_work(NewWork {
                project_id: self.project.as_str(),
                workspace: &ws,
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "Card",
                rank,
            })
            .unwrap()
            .id;
        store
            .link_board_run(work, self.project.as_str(), self.task)
            .unwrap();
        self.host
            .scheduler
            .configure_agent_work(work, Provider::ClaudeCode, false, Some("A-1"))
            .unwrap();
        store
            .authorize_direct_execution(work, b"brief", "human", 10)
            .unwrap();
        work
    }

    /// A run of the card the scheduler has claimed: it holds a slot and a workspace.
    fn claimed(&self, rank: i64) -> Claim {
        let work = self.queued(rank);
        self.host
            .scheduler
            .claim_work_now(work, 11, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap()
    }

    /// The card's worktree, marked in use as the board does when a run is linked to it.
    fn worktree(&self) {
        self.conn
            .execute(
                "INSERT INTO board_worktrees (project_id, task_id, path, branch, base_ref, base_sha,
                        repo_root, mode, state, reason)
                 VALUES (?1, ?2, '/wt/t', 'agboard/t', 'main', 'abc', '/repo', 'worktree',
                         'in_use', '')",
                rusqlite::params![self.project.as_str(), self.task],
            )
            .unwrap();
    }

    fn count(&self, sql: &str, work: WorkId) -> i64 {
        self.conn
            .query_row(sql, [work.0], |row| row.get(0))
            .unwrap()
    }

    fn worktree_state(&self) -> String {
        self.conn
            .query_row("SELECT state FROM board_worktrees", [], |row| row.get(0))
            .unwrap()
    }

    /// The session of the run says it is running, with its connection's secret.
    fn running_on(&self, secret: &str) {
        let ctx = ChangeContext {
            actor: Actor::Ai,
            reason: "Working.".into(),
        };
        self.files
            .set_agent_status_connected(
                &self.project,
                self.task,
                RunState::Running,
                ctx,
                secret,
                t0(),
            )
            .unwrap();
    }

    fn end(&self, work: WorkId, end: RunEnd) -> Ended {
        self.host.end_run(&self.files, work, end).unwrap()
    }
}

#[test]
fn a_queued_run_a_person_stops_ends_with_its_time_and_gives_everything_back() {
    let fx = fx();
    let work = fx.queued(1);
    fx.worktree();
    fx.conn
        .execute(
            "INSERT INTO scheduler_waiting (work_id) VALUES (?1)",
            [work.0],
        )
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Stopped), Ended::Released);

    let run = fx
        .host
        .store
        .board_run_state(fx.project.as_str(), fx.task)
        .unwrap();
    assert_eq!(run.state, "ended");
    assert_eq!(run.work_id, Some(work.0));
    assert!(run.stopped);
    assert!(run.ended_at.is_some());
    assert_eq!(fx.worktree_state(), "ready");
    let waiting = "SELECT COUNT(*) FROM scheduler_waiting WHERE work_id = ?1";
    assert_eq!(fx.count(waiting, work), 0);
    let lane = "SELECT lane = 'canceled' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(lane, work), 1);
    // Ending again finds nothing more to give back.
    assert_eq!(fx.end(work, RunEnd::Stopped), Ended::Released);
}

#[test]
fn a_run_that_holds_a_slot_is_never_closed_behind_the_workers_back() {
    let fx = fx();
    let claim = fx.claimed(1);
    let work = claim.work_id;
    // Reserved, with no process yet: nothing is recorded and nothing changes.
    assert_eq!(fx.end(work, RunEnd::Finished), Ended::Starting);
    assert_eq!(fx.end(work, RunEnd::Stopped), Ended::Starting);
    let stopped = "SELECT stopped_at IS NOT NULL FROM board_runs WHERE work_id = ?1";
    assert_eq!(fx.count(stopped, work), 0);
    let held =
        "SELECT COUNT(*) FROM scheduler_dispatches WHERE work_id = ?1 AND state != 'released'";
    assert_eq!(fx.count(held, work), 1);
    let reserved = "SELECT COUNT(*) FROM scheduler_workspaces WHERE work_id = ?1";
    assert_eq!(fx.count(reserved, work), 1);

    // A recorded process that has already left: the stop is recorded and the worker is left to
    // see the end, so the slot stays until it does.
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'running', pid = 999999,
                 process_fingerprint = 'gone' WHERE work_id = ?1",
            [work.0],
        )
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Finished), Ended::Stopping);
    assert_eq!(fx.count(stopped, work), 1);
    assert_eq!(fx.count(held, work), 1);

    // The worker saw it leave: the next call closes the run.
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'released' WHERE work_id = ?1",
            [work.0],
        )
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Finished), Ended::Released);
    assert_eq!(fx.count(reserved, work), 0);
    let done = "SELECT lane = 'done' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(done, work), 1);
}

#[test]
fn a_replaced_run_gives_way_only_while_it_waits() {
    let fx = fx();
    let claim = fx.claimed(1);
    assert_eq!(fx.end(claim.work_id, RunEnd::Replaced), Ended::Starting);
    let work = fx.queued(2);
    assert_eq!(fx.end(work, RunEnd::Replaced), Ended::Released);
    let run = "SELECT ended_at IS NULL AND stopped_at IS NULL FROM board_runs WHERE work_id = ?1";
    assert_eq!(fx.count(run, work), 1);
    let lane = "SELECT lane = 'canceled' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(lane, work), 1);
}

#[test]
fn an_archived_card_keeps_no_connection_of_its_run() {
    let fx = fx();
    let claim = fx.claimed(1);
    let connections = RunConnections::new(&fx.shared, fx.host.store.clone());
    let secret = connections.allocate(&claim).unwrap().unwrap();
    fx.running_on(&secret);
    let card = || fx.files.task(&fx.project, fx.task).unwrap();
    assert!(card().run_connection_id.is_some());
    fx.files.archive_task(&fx.project, fx.task, t0()).unwrap();
    // The process left without the worker releasing its connection.
    fx.host.scheduler.release_unstarted(&claim).unwrap();

    assert_eq!(fx.end(claim.work_id, RunEnd::Finished), Ended::Released);
    assert!(card().run_connection_id.is_none());
    assert!(
        fx.files
            .verify_connection(&fx.project, &secret, t0())
            .is_err()
    );
}

#[test]
fn ending_an_earlier_run_leaves_the_connection_of_a_later_one() {
    let fx = fx();
    let first = fx.claimed(1);
    fx.host.scheduler.release_unstarted(&first).unwrap();
    let second = fx.claimed(2);
    let connections = RunConnections::new(&fx.shared, fx.host.store.clone());
    let secret = connections.allocate(&second).unwrap().unwrap();
    fx.running_on(&secret);
    assert_eq!(fx.end(first.work_id, RunEnd::Stopped), Ended::Released);
    assert!(
        fx.files
            .verify_connection(&fx.project, &secret, t0())
            .is_ok()
    );
    let card = fx.files.task(&fx.project, fx.task).unwrap();
    assert!(card.run_connection_id.is_some());
}

#[test]
fn a_deleted_cards_run_forgets_what_the_recovery_counted() {
    let fx = fx();
    let work = fx.queued(1);
    let owner = RunOwner::Card(fx.task);
    let store = &fx.host.store;
    store
        .record_recovery(fx.project.as_str(), &owner, "failed", 1, 0, None)
        .unwrap();
    store
        .record_recovery(fx.project.as_str(), &owner, "raised", 1, 0, Some("Q-1"))
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Deleted), Ended::Released);
    assert!(
        store
            .recovery_rows(fx.project.as_str(), &owner)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_end_of_an_earlier_run_leaves_the_worktree_a_later_run_of_the_card_holds() {
    let fx = fx();
    let earlier = fx.queued(1);
    let later = fx.queued(2);
    fx.worktree();
    let store = &fx.host.store;
    store
        .record_board_run_end(earlier, 10, Some(0), &[])
        .unwrap();
    assert_eq!(fx.worktree_state(), "in_use");
    assert!(store.finish_run(earlier, 11, RunEnd::Finished).unwrap());
    assert_eq!(fx.worktree_state(), "in_use");
    assert!(
        !store
            .release_unheld_worktree(fx.project.as_str(), fx.task)
            .unwrap()
    );
    assert!(store.finish_run(later, 12, RunEnd::Finished).unwrap());
    assert_eq!(fx.worktree_state(), "ready");
    // The time the process left stays the end of the earlier run.
    let ended = "SELECT ended_at FROM board_runs WHERE work_id = ?1";
    assert_eq!(fx.count(ended, earlier), 10);
}
