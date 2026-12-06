//! Only a card in Todo or Doing runs. A start of a card in the Backlog, in Done, or archived is
//! refused with the reason, whoever asks for it (the board page and an orchestrator chat reach
//! the same route), and no run is queued.

mod common;

use board_core::business::store::{AgentRoles, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;

struct Board {
    _home: tempfile::TempDir,
    server: Running,
    store: FileStore,
    project: ProjectId,
}

fn board() -> Board {
    let home = tempfile::tempdir().unwrap();
    let store = FileStore::open(&home.path().join("shared"));
    let project = store.create_project("Alpha", Utc::now()).unwrap().id;
    store
        .register_agent(
            &project,
            "Coder",
            AgentRoles::BOTH,
            Some("claude-code"),
            Utc::now(),
        )
        .unwrap();
    let server = Running::start(home.path());
    Board {
        _home: home,
        server,
        store,
        project,
    }
}

fn new_task() -> NewTask {
    NewTask {
        title: "Work".into(),
        description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
            .into(),
        assignee: Assignee::Ai,
        actor: Actor::Human,
        draft: None,
    }
}

impl Board {
    /// Asks to run the card; the refusal's status and its reason.
    fn run(&self, id: i64) -> (u16, String) {
        let path = format!("/api/projects/{}/tasks/{id}/run", self.project.as_str());
        let reply = self.server.write("POST", &path, Some("{}"));
        let reason = reply.json()["error"]["reason"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        (reply.status, reason)
    }

    fn queued(&self, id: i64) -> String {
        let path = format!("/api/projects/{}/tasks/{id}/run", self.project.as_str());
        self.server.get(&path).json()["state"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

#[test]
fn a_card_in_the_backlog_does_not_run() {
    let b = board();
    let id = b
        .store
        .create_task_in_backlog(&b.project, new_task(), Utc::now())
        .unwrap()
        .id;
    let (status, reason) = b.run(id);
    assert_eq!(status, 409);
    assert!(reason.contains("Backlog"), "{reason}");
    assert_eq!(b.queued(id), "none");
}

#[test]
fn a_done_card_does_not_run() {
    let b = board();
    let id = b
        .store
        .create_task(&b.project, new_task(), Utc::now())
        .unwrap()
        .id;
    let ctx = ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    };
    b.store
        .move_work_task_for_user(&b.project, id, Column::Done, ctx, Utc::now())
        .unwrap();
    let (status, reason) = b.run(id);
    assert_eq!(status, 409);
    assert!(reason.contains("done"), "{reason}");
    assert_eq!(b.queued(id), "none");
}

#[test]
fn an_archived_card_does_not_run() {
    let b = board();
    let id = b
        .store
        .create_task(&b.project, new_task(), Utc::now())
        .unwrap()
        .id;
    b.store.archive_task(&b.project, id, Utc::now()).unwrap();
    let (status, reason) = b.run(id);
    assert_eq!(status, 409);
    assert!(reason.contains("archived"), "{reason}");
    assert_eq!(b.queued(id), "none");
}
