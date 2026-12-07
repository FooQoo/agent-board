//! The approval of one report to a protected card, checked in the file store with made-up chats:
//! a chat with no connection may not write an agent's card in Doing, and a person's approval of
//! a `result_return` request lets it write that one report, once, and nothing else. Denied,
//! unanswered, expired, changed, or another chat's approvals write nothing.

mod common;

use board_core::business::decisions::record::{Approval, ApprovalKind, ReportScope};
use board_core::business::results::{ResultInput, ReturnGrant, ReturnInput, ReturnedResult};
use board_core::business::store::{ApprovedRequest, ApprovedVia, FileStore, enter_session_writes};
use board_core::domain::{Actor, ChangeContext, Column, ProjectId, ResultKind};
use board_core::error::CliError;
use chrono::{DateTime, Duration, Utc};
use tempfile::{TempDir, tempdir};

const PID: u32 = 4242;

/// One met acceptance condition, so a card can go to Doing.
const AC: &str =
    "--desc=---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: true\n---\n";

/// Card #1 of Demo: an agent's card in Doing, ready for its final result.
fn board() -> (TempDir, FileStore, ProjectId) {
    let dir = tempdir().unwrap();
    common::demo_project(dir.path());
    let store = FileStore::open(&dir.path().join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    (dir, store, project)
}

fn input(summary: &str) -> ReturnInput {
    ReturnInput {
        summary: summary.into(),
        checked: Some("Unit tests pass".into()),
        link: Some("https://github.com/example/app/pull/7".into()),
        key: None,
        finish: true,
    }
}

fn no_runs(
    _: &std::path::Path,
    _: &ProjectId,
    _: &mut [board_core::business::store::model::TaskView],
) {
}

/// The request a chat files for `scope`, as the command line builds it.
fn request(pid: u32, scope: ReportScope) -> Approval {
    Approval {
        kind: ApprovalKind::ResultReturn,
        tool: "claude-code".into(),
        working_folder: "a-folder".into(),
        session_label: format!("claude-code {pid}"),
        session_key: format!("claude-code:{pid}:abcd"),
        process_pid: pid,
        process_fingerprint: format!("{pid}:Mon Nov 30 08:00:00 2026"),
        secret_digest: format!("{pid:064x}"),
        chain: vec![format!("{}:x", pid + 1), format!("{pid}:y")],
        phrase: "amber-birch-cedar".into(),
        refused: None,
        report: Some(scope),
    }
}

fn grant(id: &str, pid: u32) -> ReturnGrant {
    ReturnGrant {
        question_id: id.into(),
        secret_digest: format!("{pid:064x}"),
        process_pid: pid,
        process_fingerprint: format!("{pid}:Mon Nov 30 08:00:00 2026"),
        tool: "claude-code".into(),
    }
}

/// File the request of chat `PID` for `summary` to card `task`, at `at`. Returns its id.
fn ask(
    store: &FileStore,
    project: &ProjectId,
    task: i64,
    summary: &str,
    at: DateTime<Utc>,
) -> String {
    let scope = store
        .return_scope(project, task, &input(summary), &no_runs)
        .unwrap();
    store
        .file_approval_request(project, request(PID, scope), at)
        .unwrap()
        .question
        .id
}

fn give(
    store: &FileStore,
    project: &ProjectId,
    task: i64,
    summary: &str,
    grant: Option<&ReturnGrant>,
    at: DateTime<Utc>,
) -> Result<ReturnedResult, CliError> {
    store.return_result(project, task, input(summary), grant, &no_runs, at)
}

fn approve(store: &FileStore, project: &ProjectId, id: &str, at: DateTime<Utc>) {
    let approved = store
        .approve_request(project, id, ApprovedVia::Phone, at, &|_| Ok(false))
        .unwrap();
    assert!(matches!(approved, ApprovedRequest::Report { task_id: _ }));
}

fn refusal(result: Result<ReturnedResult, CliError>) -> String {
    match result {
        Err(CliError::ReturnRefused { reason }) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn results(store: &FileStore, project: &ProjectId, task: i64) -> usize {
    store.task(project, task).unwrap().results.len()
}

#[test]
fn the_approved_report_is_written_once_and_the_card_completes() {
    let (_dir, store, project) = board();
    let _chat = enter_session_writes(|| None);
    let now = Utc::now();
    // Without an approval the chat may not write the card.
    assert!(matches!(
        give(&store, &project, 1, "Fixed it", None, now),
        Err(CliError::NotConnected)
    ));
    let id = ask(&store, &project, 1, "Fixed it", now);
    approve(&store, &project, &id, now);
    // Approving opens no connection.
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());

    let written = give(&store, &project, 1, "Fixed it", Some(&grant(&id, PID)), now).unwrap();
    assert!(written.created);
    assert_eq!(written.result.kind, ResultKind::Final);
    assert!(written.done, "the card completes as usual");
    // A retry returns the one result.
    let again = give(&store, &project, 1, "Fixed it", Some(&grant(&id, PID)), now).unwrap();
    assert!(!again.created);
    assert_eq!(again.result, written.result);
    assert_eq!(results(&store, &project, 1), 1);
}

#[test]
fn the_approval_lets_nothing_else_through_the_write_guard() {
    let (_dir, store, project) = board();
    let _chat = enter_session_writes(|| None);
    let now = Utc::now();
    let mut scope = store
        .return_scope(&project, 1, &input("Fixed it"), &no_runs)
        .unwrap();
    // Approved as a report, so the card stays in Doing.
    scope.as_final = false;
    let id = store
        .file_approval_request(&project, request(PID, scope), now)
        .unwrap()
        .question
        .id;
    approve(&store, &project, &id, now);
    let written = give(&store, &project, 1, "Fixed it", Some(&grant(&id, PID)), now).unwrap();
    assert_eq!(written.result.kind, ResultKind::Progress);
    assert_eq!(written.report_only.len(), 1);
    assert_eq!(written.report_only[0].code(), "approved_as_report");
    assert!(!written.done);
    // After the write the guard is back: another result or a move is refused.
    let other = store.add_result(
        &project,
        1,
        ResultInput {
            kind: ResultKind::Progress,
            title: None,
            summary: "Another".into(),
            link: None,
            images: Vec::new(),
            key: None,
            published: None,
            plan: None,
        },
        now,
    );
    assert!(matches!(other, Err(CliError::NotConnected)), "{other:?}");
    let moved = store.move_work_task(
        &project,
        1,
        Column::Done,
        ChangeContext {
            actor: Actor::Ai,
            reason: "Done.".into(),
        },
        now,
    );
    assert!(moved.is_err(), "{moved:?}");
    assert_eq!(store.task(&project, 1).unwrap().task_status, Column::Doing);
}

#[test]
fn a_denied_unanswered_or_expired_approval_writes_nothing() {
    let (_dir, store, project) = board();
    let _chat = enter_session_writes(|| None);
    let now = Utc::now();
    let id = ask(&store, &project, 1, "Fixed it", now);
    // Not answered yet.
    let open = give(&store, &project, 1, "Fixed it", Some(&grant(&id, PID)), now);
    assert_eq!(refusal(open), "not_approved");
    // Denied.
    store.deny_orchestrator(&project, &id, now).unwrap();
    let denied = give(&store, &project, 1, "Fixed it", Some(&grant(&id, PID)), now);
    assert_eq!(refusal(denied), "not_approved");
    // Approved, but used after its time.
    let id = ask(&store, &project, 1, "Fixed it again", now);
    approve(&store, &project, &id, now);
    let late = now + Duration::seconds(601);
    let expired = give(
        &store,
        &project,
        1,
        "Fixed it again",
        Some(&grant(&id, PID)),
        late,
    );
    assert_eq!(refusal(expired), "expired");
    assert_eq!(results(&store, &project, 1), 0);
}

#[test]
fn the_approval_is_for_its_own_words_card_and_chat_only() {
    let (dir, store, project) = board();
    // Card #2 is another agent's card in Doing.
    let (code, _, err) = common::run_cli(
        dir.path(),
        &[
            "--project",
            "Demo",
            "add",
            "Second",
            AC,
            "--assignee",
            "ai",
            "--actor",
            "human",
        ],
    );
    assert_eq!(code, 0, "{err}");
    store
        .move_work_task_for_user(
            &project,
            2,
            Column::Doing,
            ChangeContext {
                actor: Actor::Human,
                reason: "Start.".into(),
            },
            Utc::now(),
        )
        .unwrap();
    let _chat = enter_session_writes(|| None);
    let now = Utc::now();
    let id = ask(&store, &project, 1, "Fixed it", now);
    approve(&store, &project, &id, now);
    let other_words = give(
        &store,
        &project,
        1,
        "Fixed more",
        Some(&grant(&id, PID)),
        now,
    );
    assert_eq!(refusal(other_words), "changed");
    let other_card = give(&store, &project, 2, "Fixed it", Some(&grant(&id, PID)), now);
    assert_eq!(refusal(other_card), "changed");
    let other_chat = give(
        &store,
        &project,
        1,
        "Fixed it",
        Some(&grant(&id, PID + 1)),
        now,
    );
    assert_eq!(refusal(other_chat), "not_approved");
    assert_eq!(results(&store, &project, 1), 0);
    assert_eq!(results(&store, &project, 2), 0);
}

#[test]
fn a_card_that_changed_while_the_request_waited_is_judged_again() {
    let (_dir, store, project) = board();
    let now = Utc::now();
    let id = {
        let _chat = enter_session_writes(|| None);
        ask(&store, &project, 1, "Fixed it", now)
    };
    approve(&store, &project, &id, now);
    // The card was finished by hand while the request waited: it takes no new report.
    store
        .move_work_task_for_user(
            &project,
            1,
            Column::Done,
            ChangeContext {
                actor: Actor::Human,
                reason: "Finished by hand.".into(),
            },
            now,
        )
        .unwrap();
    let _chat = enter_session_writes(|| None);
    let done = give(&store, &project, 1, "Fixed it", Some(&grant(&id, PID)), now);
    assert!(
        matches!(done, Err(CliError::TaskIsDone { id: 1 })),
        "{done:?}"
    );
    assert_eq!(results(&store, &project, 1), 0);
}

#[test]
fn an_orchestrator_approval_cannot_be_taken_from_a_report_request() {
    let (_dir, store, project) = board();
    let now = Utc::now();
    let id = ask(&store, &project, 1, "Fixed it", now);
    let as_orchestrator =
        store.approve_orchestrator(&project, &id, ApprovedVia::Local, now, &|_| Ok(false));
    assert!(as_orchestrator.is_err());
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());
}
