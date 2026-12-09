use chrono::{DateTime, TimeZone, Utc};

use super::*;
use crate::business::store::AgentRoles;
use crate::domain::{Actor, Assignee, NewTask};
use crate::system::scheduler::{Provider, SchedulerStore};
use crate::system::{store::NewWork, store::WorkKind};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 5, 9, 0, 0).unwrap()
}

struct Fx {
    root: tempfile::TempDir,
    shared: std::path::PathBuf,
    files: FileStore,
    store: RuntimeStore,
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
    let store = RuntimeStore::open(&root.path().join(crate::brand::DB_FILE)).unwrap();
    Fx {
        root,
        shared,
        files,
        store,
        project,
        task,
    }
}

impl Fx {
    /// A claim of a new run of the card, as the scheduler makes it just before a launch.
    fn claim(&self, rank: i64) -> Claim {
        let ws = self.root.path().join(format!("ws{rank}"));
        std::fs::create_dir_all(&ws).unwrap();
        let work = self
            .store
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
        self.store
            .link_board_run(work, self.project.as_str(), self.task)
            .unwrap();
        let scheduler = SchedulerStore::with_board(self.store.clone(), &self.shared);
        scheduler
            .configure_agent_work(work, Provider::ClaudeCode, false, Some("A-1"))
            .unwrap();
        self.store
            .authorize_direct_execution(work, b"brief", "human", 10)
            .unwrap();
        scheduler
            .claim_work_now(work, 11, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap()
    }

    /// A fresh value with nothing in memory, as a server has after it restarted.
    fn connections(&self) -> RunConnections {
        RunConnections::new(&self.shared, self.store.clone())
    }

    fn connected(&self, secret: &str) -> bool {
        self.files
            .verify_connection(&self.project, secret, t0())
            .is_ok()
    }

    fn records_file(&self) -> String {
        let path = self
            .shared
            .join("projects")
            .join(self.project.as_str())
            .join(".internal")
            .join("connections.json");
        crate::business::store::records::test_fs::read_to_string(path).unwrap_or_default()
    }
}

#[test]
fn a_restarted_server_releases_the_connection_of_an_attempt_it_did_not_open() {
    let fx = fx();
    let claim = fx.claim(1);
    let secret = fx.connections().allocate(&claim).unwrap().unwrap();
    assert!(fx.connected(&secret));
    let id = fx
        .files
        .verify_connection(&fx.project, &secret, t0())
        .unwrap()
        .connection_id;
    assert!(fx.records_file().contains(&id));

    // The server that opened it is gone; a new one releases it from the stored records.
    fx.connections().release(&claim);
    assert!(!fx.connected(&secret));
    // The revoked record does not stay behind in the file.
    assert!(!fx.records_file().contains(&id));
    // Releasing again is harmless.
    fx.connections().release(&claim);
}

#[test]
fn releasing_one_attempt_leaves_the_connection_of_another_attempt_open() {
    let fx = fx();
    let first = fx.claim(1);
    let first_secret = fx.connections().allocate(&first).unwrap().unwrap();
    // A later run of the same card replaces the first connection when it is allocated.
    let files = &fx.files;
    let second = fx.claim(2);
    let second_secret = fx.connections().allocate(&second).unwrap().unwrap();
    assert!(!fx.connected(&first_secret));
    assert!(fx.connected(&second_secret));
    // The end of the first attempt, seen late, does not touch the second run's connection.
    fx.connections().release(&first);
    assert!(fx.connected(&second_secret));
    fx.connections().release(&second);
    assert!(!fx.connected(&second_secret));
    assert!(
        files.list_agents(&fx.project).unwrap()[0]
            .connection
            .is_none()
    );
}
