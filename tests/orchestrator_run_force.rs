//! An approved orchestrator does not start a card of a planned epic alone unless the user asked
//! for it (`orchestrate run --force`): the cards of a planned epic run in the epic's run. The
//! open-ended `BUG` and `ENHANCEMENT` epics and cards outside an epic run as before, and a run
//! started with `--force` is continued without it. The orchestrator starts the epic's run itself
//! (`orchestrate run-epic`) with the checks of the epic's Run button.

mod common;

use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::business::store::{AgentRoles, ApprovedVia, FileStore};
use board_core::domain::{Actor, Assignee, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
use serde_json::Value;

const ORCH: &str = "X-Agboard-Orchestrator";

fn store_of(home: &std::path::Path) -> (FileStore, ProjectId) {
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    (store, project)
}

/// A project bound to a folder, with an agent that can run cards, and four cards in Todo: one of
/// the planned epic `PLAN`, one of `BUG`, one of `ENHANCEMENT`, and one outside an epic.
fn board(home: &std::path::Path) -> (FileStore, ProjectId) {
    let store = FileStore::open(&home.join("shared"));
    let project = store.create_project("Demo", Utc::now()).unwrap().id;
    let workspace = home.join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    store
        .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
        .unwrap();
    store
        .register_agent(
            &project,
            "Coder",
            AgentRoles {
                planning: true,
                execution: true,
            },
            Some("claude-code"),
            Utc::now(),
        )
        .unwrap();
    for id in ["PLAN", "BUG", "ENHANCEMENT"] {
        // The default epics may already be there.
        let _ = store.create_epic(
            &project,
            NewEpic {
                id: id.into(),
                name: id.into(),
                color: None,
                draft: None,
                document: None,
            },
            Utc::now(),
        );
    }
    for (title, epic) in [
        ("planned", Some("PLAN")),
        ("bug", Some("BUG")),
        ("enhancement", Some("ENHANCEMENT")),
        ("loose", None),
    ] {
        let id = store
            .create_task(
                &project,
                NewTask {
                    title: title.into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: Done.\n    done: false\n---\nwork".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id;
        if let Some(epic) = epic {
            store
                .set_task_epic(
                    &project,
                    id,
                    Some(&EpicId::normalize(epic).unwrap()),
                    Actor::Human,
                    Utc::now(),
                )
                .unwrap();
        }
        let task = store.task(&project, id).unwrap();
        if task.task_status != Column::Todo {
            store
                .move_work_task_for_user(
                    &project,
                    id,
                    Column::Todo,
                    board_core::domain::ChangeContext {
                        actor: Actor::Human,
                        reason: "Ready.".into(),
                    },
                    Utc::now(),
                )
                .unwrap();
        }
    }
    (store, project)
}

/// An orchestrator whose chat is this test process. Returns its secret.
fn approved_live(home: &std::path::Path) -> String {
    use board_core::business::decisions::record::{Approval, ApprovalKind};
    use board_core::foundation::process::fingerprint_of;
    use sha2::{Digest, Sha256};
    let secret = "orch_0123456789abcdef0123456789abcdef0123456789abcdef";
    let digest: String = Sha256::digest(secret.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let me = std::process::id();
    let fingerprint = fingerprint_of(me);
    let (store, project) = store_of(home);
    let approval = Approval {
        kind: ApprovalKind::Orchestrator,
        tool: "claude-code".into(),
        working_folder: "a-folder".into(),
        session_label: format!("claude-code {me}"),
        session_key: format!("claude-code:{me}:abcd"),
        process_pid: me,
        process_fingerprint: fingerprint.clone(),
        secret_digest: digest,
        chain: vec![fingerprint],
        phrase: "amber-birch-cedar".into(),
        refused: None,
        report: None,
    };
    let filed = store
        .file_orchestrator_request(&project, approval, Utc::now())
        .unwrap();
    let shared = store.shared_dir().to_path_buf();
    store
        .approve_orchestrator(
            &project,
            &filed.question.id,
            ApprovedVia::Local,
            Utc::now(),
            &move |processes: &[(u32, String)]| {
                board_core::system::runs::runs_board_work(&shared, processes)
            },
        )
        .unwrap();
    secret.to_string()
}

fn run(server: &Running, project: &ProjectId, id: i64, secret: &str, body: &str) -> (u16, Value) {
    let reply = server.request(
        "POST",
        &format!("/api/projects/{project}/tasks/{id}/run"),
        Some(body),
        &[(ORCH.to_string(), secret.to_string())],
        Some("application/json"),
    );
    let value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    (reply.status, value)
}

/// The board runs of a card in the run database: (work id, forced), oldest first.
fn runs_of(home: &std::path::Path, project: &ProjectId, id: i64) -> Vec<(i64, i64)> {
    let conn = rusqlite::Connection::open(home.join("agboard.db")).unwrap();
    let mut statement = conn
        .prepare(
            "SELECT work_id, forced FROM board_runs WHERE project_id = ?1 AND task_id = ?2
             ORDER BY work_id",
        )
        .unwrap();
    statement
        .query_map(rusqlite::params![project.as_str(), id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Ends a run as a person's stop does, so the card can run again: waits for its process to end
/// (the stand-in provider exits at once), then releases its slot and workspace.
fn end_run(home: &std::path::Path, work: i64) {
    let conn = rusqlite::Connection::open(home.join("agboard.db")).unwrap();
    for _ in 0..200 {
        let active: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM scheduler_dispatches WHERE work_id = ?1
                               AND state != 'released')",
                [work],
                |row| row.get(0),
            )
            .unwrap();
        if !active {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    conn.execute(
        "DELETE FROM scheduler_workspaces WHERE work_id = ?1",
        [work],
    )
    .unwrap();
    conn.execute(
        "UPDATE scheduler_dispatches SET state = 'released' WHERE work_id = ?1",
        [work],
    )
    .unwrap();
    conn.execute(
        "UPDATE work_items SET lane = 'canceled', phase = 'canceled' WHERE id = ?1",
        [work],
    )
    .unwrap();
    conn.execute(
        "UPDATE board_runs SET ended_at = 1, stopped_at = 1 WHERE work_id = ?1",
        [work],
    )
    .unwrap();
}

#[test]
fn a_planned_epics_card_runs_alone_only_with_force_and_its_continuation_needs_none() {
    let home = tempfile::tempdir().unwrap();
    let (store, project) = board(home.path());
    let secret = approved_live(home.path());
    let server = Running::start(home.path());

    // Without --force the card of the planned epic is refused, and nothing is queued or written.
    let history_before = store.task(&project, 1).unwrap().history.len();
    let (status, body) = run(&server, &project, 1, &secret, "{}");
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["code"], "epic_run_required", "{body}");
    assert_eq!(body["epicId"], "PLAN", "{body}");
    let reason = body["error"]["reason"].as_str().unwrap();
    assert!(
        reason.contains("PLAN") && reason.contains("--force"),
        "{body}"
    );
    assert!(runs_of(home.path(), &project, 1).is_empty());
    assert_eq!(
        store.task(&project, 1).unwrap().history.len(),
        history_before
    );

    // With --force it starts, marked forced, and the card's history says so.
    let (status, body) = run(&server, &project, 1, &secret, r#"{"force":true}"#);
    assert_eq!(status, 202, "{body}");
    let first = body["workId"].as_i64().unwrap();
    assert_eq!(runs_of(home.path(), &project, 1), vec![(first, 1)]);
    let history = store.task(&project, 1).unwrap().history;
    assert!(
        history
            .iter()
            .any(|entry| entry.reason.contains("alone") || entry.reason.contains("単独")),
        "{history:?}"
    );

    // The duplicate checks still apply: a second start, forced or not, is refused.
    let (status, body) = run(&server, &project, 1, &secret, r#"{"force":true}"#);
    assert_eq!(status, 409, "{body}");
    assert_ne!(body["error"]["code"], "epic_run_required", "{body}");
    assert_eq!(runs_of(home.path(), &project, 1).len(), 1);

    // Once the forced run has stopped, the next run continues it without --force, and stays
    // marked so the one after continues too.
    end_run(home.path(), first);
    let (status, body) = run(&server, &project, 1, &secret, "{}");
    assert_eq!(status, 202, "{body}");
    let second = body["workId"].as_i64().unwrap();
    assert_eq!(
        runs_of(home.path(), &project, 1),
        vec![(first, 1), (second, 1)]
    );
    end_run(home.path(), second);

    // The classification epics and a card outside an epic run as before, without --force.
    for id in [2, 3, 4] {
        let (status, body) = run(&server, &project, id, &secret, "{}");
        assert_eq!(status, 202, "card {id}: {body}");
        let work = body["workId"].as_i64().unwrap();
        assert_eq!(runs_of(home.path(), &project, id), vec![(work, 0)]);
        end_run(home.path(), work);
    }
    server.stop();
}

#[test]
fn a_request_without_an_approved_orchestrator_does_nothing() {
    let home = tempfile::tempdir().unwrap();
    let (_store, project) = board(home.path());
    let server = Running::start(home.path());
    let (status, _) = run(&server, &project, 1, "orch_invented", r#"{"force":true}"#);
    assert_eq!(status, 403);
    assert!(runs_of(home.path(), &project, 1).is_empty());
    server.stop();
}

fn run_epic(
    server: &Running,
    project: &ProjectId,
    epic: &str,
    secret: &str,
    body: &str,
) -> (u16, Value) {
    let reply = server.request(
        "POST",
        &format!("/api/projects/{project}/epics/{epic}/run"),
        Some(body),
        &[(ORCH.to_string(), secret.to_string())],
        Some("application/json"),
    );
    let value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    (reply.status, value)
}

#[test]
fn an_approved_orchestrator_starts_an_epics_run_with_the_run_buttons_checks() {
    let home = tempfile::tempdir().unwrap();
    let (store, project) = board(home.path());
    let coder = store
        .list_agents(&project)
        .unwrap()
        .into_iter()
        .find(|agent| agent.name == "Coder")
        .unwrap()
        .id;
    let server = Running::start(home.path());

    // Without an approved orchestrator the route is refused and nothing starts.
    let (status, _) = run_epic(&server, &project, "PLAN", "orch_invented", "{}");
    assert_eq!(status, 403);
    assert!(runs_of(home.path(), &project, 1).is_empty());

    let secret = approved_live(home.path());
    // An epic with nothing left to run is refused with the reason the button's call gets.
    store
        .create_epic(
            &project,
            NewEpic {
                id: "EMPTY".into(),
                name: "EMPTY".into(),
                color: None,
                draft: None,
                document: None,
            },
            Utc::now(),
        )
        .unwrap();
    let (status, body) = run_epic(&server, &project, "EMPTY", &secret, "{}");
    assert_eq!(status, 409, "{body}");
    assert_eq!(
        body["error"]["reason"], "No card of this epic is left to run.",
        "{body}"
    );

    // With an agent that can run it, the epic's run starts as a press of its Run button does.
    let history_before = store.task(&project, 1).unwrap().history.len();
    let (status, body) = run_epic(
        &server,
        &project,
        "PLAN",
        &secret,
        &serde_json::json!({ "agentId": coder }).to_string(),
    );
    assert_eq!(status, 202, "{body}");
    assert_eq!(body["remainingTaskIds"], serde_json::json!([1]), "{body}");
    assert!(body["hasRun"].as_bool().unwrap_or(false), "{body}");
    assert_eq!(
        store.task(&project, 1).unwrap().agent_id.as_deref(),
        Some(coder.as_str())
    );
    assert!(store.task(&project, 1).unwrap().history.len() >= history_before);

    // The card of the epic still does not run alone; the epic's run is the way.
    let (status, body) = run(&server, &project, 1, &secret, "{}");
    assert_eq!(status, 409, "{body}");
    server.stop();
}
