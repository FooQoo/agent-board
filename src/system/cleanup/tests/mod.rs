//! The ends of runs: what each gives back, and what it leaves alone.

mod close;
mod connections;
mod epic;
mod purge;
mod restart;

use std::sync::Arc;

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::Connection;

use super::{Ended, RunEnd};
use crate::business::store::{AgentRoles, FileStore};
use crate::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use crate::system::resources::RunConnections;
use crate::system::scheduler::{Claim, Provider};
use crate::system::{
    runs::RunOwner, store::NewWork, store::RuntimeHost, store::WorkId, store::WorkKind,
};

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
