//! "Run now" and the automatic queueing on Backlog -> Todo pick the AI tool from the agent the
//! task is assigned to, and do nothing (409, or no queue) when that agent has no tool.

use std::sync::mpsc;

use board_core::business::store::FileStore;
use board_core::business::store::watch::WatchMode;
use board_core::domain::{Actor, Assignee, NewTask, ProjectId};
use board_core::server::{self, ServeConfig};
use chrono::{TimeZone, Utc};
use serde_json::{Value, json};
use tokio::sync::oneshot;

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 29, 9, 0, 0).unwrap()
}

fn new_task(title: &str) -> NewTask {
    NewTask {
        title: title.into(),
        description:
            "---\nacceptance:\n  - id: AC-1\n    text: It is done.\n    done: false\n---\ndo it"
                .into(),
        assignee: Assignee::Ai,
        actor: Actor::Human,
        draft: None,
    }
}

struct Board {
    _home: tempfile::TempDir,
    base: String,
    token: String,
    project: ProjectId,
    store: FileStore,
    stop: Option<oneshot::Sender<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Board {
    fn start() -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        let workspace = std::fs::canonicalize(&workspace).unwrap();
        store.bind_folder(&project, &workspace).unwrap();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        let dir = home.path().to_path_buf();
        let handle = std::thread::spawn(move || {
            server::run_until_in(
                &dir,
                WatchMode::Poll,
                ServeConfig { port: 0 },
                async move {
                    let _ = stop_rx.await;
                },
                move |addr| {
                    let _ = ready_tx.send(format!("http://127.0.0.1:{}", addr.port()));
                },
            )
            .unwrap();
        });
        let base = ready_rx.recv().unwrap();
        let html = ureq::get(&format!("{base}/"))
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap();
        let marker = r#"name="agboard-token" content=""#;
        let start = html.find(marker).expect("page token meta") + marker.len();
        let end = html[start..].find('"').unwrap() + start;
        let token = html[start..end].to_owned();
        Board {
            _home: home,
            base,
            token,
            project,
            store,
            stop: Some(stop_tx),
            handle: Some(handle),
        }
    }

    /// POST and return the status with the JSON body.
    fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let mut response = ureq::post(&format!("{}{path}", self.base))
            .config()
            .http_status_as_error(false)
            .build()
            .header("Origin", &self.base)
            .header("Sec-Fetch-Site", "same-origin")
            .header("X-Agboard-Token", &self.token)
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .unwrap();
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    fn queued(&self) -> usize {
        let conn = rusqlite::Connection::open(self._home.path().join("agboard.db")).unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM work_items WHERE project_id = ?1",
                [self.project.as_str()],
                |row| row.get(0),
            )
            .unwrap();
        usize::try_from(count).unwrap()
    }

    fn run(&self, id: i64) -> (u16, Value) {
        self.post(
            &format!("/api/projects/{}/tasks/{id}/run", self.project),
            json!({}),
        )
    }

    fn send(&self, id: i64) -> (u16, Value) {
        self.post(
            &format!("/api/projects/{}/tasks/{id}/send", self.project),
            json!({}),
        )
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn run_now_uses_the_tool_of_the_tasks_agent_and_refuses_without_one() {
    let board = Board::start();
    let store = &board.store;
    let project = &board.project;
    let plain = store
        .register_agent(
            project,
            "Plain",
            board_core::business::store::AgentRoles::NONE,
            None,
            now(),
        )
        .unwrap();
    let coder = store
        .register_agent(
            project,
            "Coder",
            board_core::business::store::AgentRoles::NONE,
            Some("claude-code"),
            now(),
        )
        .unwrap();
    let default_task = store
        .create_task(project, new_task("default"), now())
        .unwrap()
        .id;
    let plain_task = store
        .create_task(project, new_task("plain"), now())
        .unwrap()
        .id;
    store
        .assign_task_agent(
            project,
            plain_task,
            Some(&plain.id),
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();
    let coder_task = store
        .create_task(project, new_task("coder"), now())
        .unwrap()
        .id;
    store
        .assign_task_agent(
            project,
            coder_task,
            Some(&coder.id),
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();

    // No agent has the execution role, so the unassigned card is refused with `no_agent_for_role`.
    let (status, body) = board.run(default_task);
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["code"], "no_agent_for_role", "{body}");
    let reason = body["error"]["reason"].as_str().unwrap();
    assert!(
        reason.contains("execution role") && reason.contains("settings"),
        "{body}"
    );
    assert!(!reason.contains("tool"), "{body}");

    // "Plain" is a live agent with no tool: refused asking to choose a tool in settings.
    let (status, body) = board.run(plain_task);
    assert_eq!(status, 409, "{body}");
    assert!(body.get("code").is_none(), "{body}");
    assert!(
        body["error"]["reason"]
            .as_str()
            .unwrap()
            .contains("no agent with a tool"),
        "{body}"
    );
    assert_eq!(board.queued(), 0);

    let (status, body) = board.run(coder_task);
    assert_eq!(status, 202, "{body}");
    assert_eq!(body["queued"], true);
    assert_eq!(board.queued(), 1);
}

#[test]
fn run_now_distinguishes_missing_execution_role_archived_agent_and_person() {
    let board = Board::start();
    let store = &board.store;
    let project = &board.project;
    let roles_none = board_core::business::store::AgentRoles::NONE;
    let roles_exec = board_core::business::store::AgentRoles {
        planning: false,
        execution: true,
    };

    // Register a planning-only agent so new AI cards start without an assignee.
    let planner = store
        .register_agent(
            project,
            "Planner",
            board_core::business::store::AgentRoles {
                planning: true,
                execution: false,
            },
            Some("claude-code"),
            now(),
        )
        .unwrap();
    let unassigned = store
        .create_task(project, new_task("unassigned"), now())
        .unwrap()
        .id;

    // No agent has the execution role.
    let (status, body) = board.run(unassigned);
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["code"], "no_agent_for_role", "{body}");
    let reason = body["error"]["reason"].as_str().unwrap();
    assert!(
        reason.contains("execution role") && reason.contains("settings"),
        "{body}"
    );
    assert!(!reason.contains("tool"), "{body}");
    assert_eq!(board.queued(), 0);

    // A card assigned to an agent that was later deleted (archived), even when another live agent
    // has the execution role.
    let doomed = store
        .register_agent(project, "Temp", roles_none, Some("claude-code"), now())
        .unwrap();
    let orphaned = store
        .create_task(project, new_task("orphaned"), now())
        .unwrap()
        .id;
    store
        .assign_task_agent(
            project,
            orphaned,
            Some(&doomed.id),
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();
    store
        .archive_agent(
            project,
            &doomed.id,
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();
    store
        .update_agent(project, &planner.id, None, Some(roles_exec), None, None)
        .unwrap();

    let (status, body) = board.run(orphaned);
    assert_eq!(status, 409, "{body}");
    assert!(body.get("code").is_none(), "{body}");
    let reason = body["error"]["reason"].as_str().unwrap();
    assert!(
        reason.contains("deleted") && reason.contains("choose another agent"),
        "{body}"
    );
    assert!(!reason.contains("tool"), "{body}");
    assert_eq!(board.queued(), 0);

    // A person's card is refused as assigned to a person, not as missing an execution role.
    let human_task = store
        .create_task(
            project,
            NewTask {
                title: "human".into(),
                description: "do it".into(),
                assignee: Assignee::Human,
                actor: Actor::Human,
                draft: None,
            },
            now(),
        )
        .unwrap()
        .id;
    let (status, body) = board.run(human_task);
    assert_eq!(status, 409, "{body}");
    assert!(
        body["error"]["reason"].as_str().unwrap().contains("person"),
        "{body}"
    );
    assert_eq!(board.queued(), 0);

    // Once an execution agent exists, the unassigned card can run. A queued card reserves the
    // workspace, so the reassigned orphaned card is run in its own test below.
    let (status, body) = board.run(unassigned);
    assert_eq!(status, 202, "{body}");
    assert_eq!(board.queued(), 1);
}

#[test]
fn run_now_accepts_a_card_whose_deleted_agent_was_replaced() {
    let board = Board::start();
    let store = &board.store;
    let project = &board.project;
    let doomed = store
        .register_agent(
            project,
            "Temp",
            board_core::business::store::AgentRoles::NONE,
            Some("claude-code"),
            now(),
        )
        .unwrap();
    let orphaned = store
        .create_task(project, new_task("orphaned"), now())
        .unwrap()
        .id;
    store
        .assign_task_agent(
            project,
            orphaned,
            Some(&doomed.id),
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();
    store
        .archive_agent(
            project,
            &doomed.id,
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();
    let executor = store
        .register_agent(
            project,
            "Executor",
            board_core::business::store::AgentRoles {
                planning: false,
                execution: true,
            },
            Some("claude-code"),
            now(),
        )
        .unwrap();
    store
        .assign_task_agent(
            project,
            orphaned,
            Some(&executor.id),
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();
    let (status, body) = board.run(orphaned);
    assert_eq!(status, 202, "{body}");
    assert_eq!(board.queued(), 1);
}

#[test]
fn sending_to_todo_queues_no_work_even_when_the_agent_has_a_tool() {
    let board = Board::start();
    let store = &board.store;
    let project = &board.project;
    let coder = store
        .register_agent(
            project,
            "Coder",
            board_core::business::store::AgentRoles::NONE,
            Some("codex"),
            now(),
        )
        .unwrap();
    let without = store
        .create_task_in_backlog(project, new_task("no tool"), now())
        .unwrap()
        .id;
    let (status, _) = board.send(without);
    assert_eq!(status, 200);
    assert_eq!(board.queued(), 0);

    let with = store
        .create_task_in_backlog(project, new_task("tool"), now())
        .unwrap()
        .id;
    store
        .assign_task_agent(
            project,
            with,
            Some(&coder.id),
            &board_core::system::runs::state::overlay_tasks,
            now(),
        )
        .unwrap();
    let (status, _) = board.send(with);
    assert_eq!(status, 200);
    // Only "Run now" starts work, so sending leaves no queued row behind.
    assert_eq!(board.queued(), 0);
}

impl Board {
    fn run_state(&self, id: i64) -> Value {
        let text = ureq::get(&format!(
            "{}/api/projects/{}/tasks/{id}/run",
            self.base, self.project
        ))
        .call()
        .unwrap()
        .body_mut()
        .read_to_string()
        .unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn coder_task(&self, title: &str) -> i64 {
        let coder = self
            .store
            .register_agent(
                &self.project,
                title,
                board_core::business::store::AgentRoles::NONE,
                Some("claude-code"),
                now(),
            )
            .unwrap();
        let id = self
            .store
            .create_task(&self.project, new_task(title), now())
            .unwrap()
            .id;
        self.store
            .assign_task_agent(
                &self.project,
                id,
                Some(&coder.id),
                &board_core::system::runs::state::overlay_tasks,
                now(),
            )
            .unwrap();
        id
    }
}

#[test]
fn run_now_refuses_a_task_that_is_already_queued_or_running() {
    let board = Board::start();
    let id = board.coder_task("coder");
    assert_eq!(board.run_state(id)["state"], "none");

    let (status, body) = board.run(id);
    assert_eq!(status, 202, "{body}");
    let state = board.run_state(id);
    assert!(
        ["queued", "running", "ended"].contains(&state["state"].as_str().unwrap()),
        "{state}"
    );

    // While the work is queued or running, a second press is refused and queues nothing.
    if state["state"] != "ended" {
        let (status, body) = board.run(id);
        assert_eq!(status, 409, "{body}");
        assert!(
            body["error"]["reason"]
                .as_str()
                .unwrap()
                .contains("already"),
            "{body}"
        );
        assert_eq!(board.queued(), 1);
    }
}

#[test]
fn simultaneous_run_now_requests_for_one_task_queue_it_once() {
    let board = Board::start();
    let id = board.coder_task("coder");
    let statuses: Vec<u16> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4).map(|_| scope.spawn(|| board.run(id).0)).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(
        statuses.iter().filter(|s| **s == 202).count(),
        1,
        "{statuses:?}"
    );
    assert!(
        statuses.iter().all(|s| *s == 202 || *s == 409),
        "{statuses:?}"
    );
    assert_eq!(board.queued(), 1);
}
