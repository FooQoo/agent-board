//! A person's send of a selection of Backlog cards moves the whole epic in one request; the send
//! of one card, from the screen or by `agboard mv`, does not. Every test uses a temporary data
//! area; servers listen on port 0.

mod common;

use std::path::Path;

use board_core::business::store::FileStore;
use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::domain::{Actor, Assignee, Draft, NewTask, ProjectId};
use chrono::{TimeZone, Utc};
use common::{Running, json_ok, run_cli};
use serde_json::{Value, json};

/// A body with one open acceptance condition: an AI card needs one to leave the Backlog.
const WITH_CONDITION: &str =
    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nDo it.\n";

fn run(home: &Path, args: &[&str]) -> Value {
    let mut all = vec!["--project", "Demo"];
    all.extend(args);
    all.push("--json");
    json_ok(home, &all)
}

fn add(home: &Path, title: &str, epic: Option<&str>) {
    let desc = format!("--desc={WITH_CONDITION}");
    let mut args = vec![
        "add",
        title,
        "--assignee",
        "ai",
        "--actor",
        "ai",
        "--backlog",
        &desc,
    ];
    if let Some(epic) = epic {
        args.extend(["--epic", epic]);
    }
    run(home, &args);
}

/// Demo with epic HOTL (cards 1-3 in the Backlog, card 4 in Doing), epic LATER (card 5) and a card
/// without an epic (6).
fn fixture() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let (code, _, err) = run_cli(home.path(), &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    for id in ["HOTL", "LATER"] {
        run(
            home.path(),
            &["epic", "add", id, "--name", id, "--actor", "ai"],
        );
    }
    for title in ["A", "B", "C"] {
        add(home.path(), title, Some("HOTL"));
    }
    run(
        home.path(),
        &[
            "add",
            "D",
            "--assignee",
            "ai",
            "--actor",
            "ai",
            "--epic",
            "HOTL",
            &format!("--desc={WITH_CONDITION}"),
        ],
    );
    add(home.path(), "E", Some("LATER"));
    add(home.path(), "F", None);
    home
}

fn project_id(home: &Path) -> String {
    json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The card as the file store reads it, as JSON.
fn task(home: &Path, base: &str, id: i64) -> Value {
    let store = FileStore::open(&home.join("shared"));
    let project: ProjectId = base.trim_start_matches("/api/projects/").parse().unwrap();
    serde_json::to_value(store.task(&project, id).unwrap()).unwrap()
}

fn last_reason(task: &Value) -> String {
    task["history"].as_array().unwrap().last().unwrap()["reason"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn one_request_moves_the_asked_card_with_the_rest_of_its_epic() {
    let home = fixture();
    let base = format!("/api/projects/{}", project_id(home.path()));
    let server = Running::start(home.path());
    start_card_four(&server, &base);

    let reply = server.write(
        "POST",
        &format!("{base}/tasks/send"),
        Some(&json!({"taskIds": [2]}).to_string()),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body["sent"], json!([1, 2, 3]));
    assert_eq!(body["epics"], json!([{"epicId": "HOTL", "count": 3}]));
    assert_eq!(body["changed"], true);

    let statuses: Vec<String> = (1..=6)
        .map(|id| {
            task(home.path(), &base, id)["taskStatus"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    // Doing stays; the other epic and the card without an epic stay in the Backlog.
    assert_eq!(
        statuses,
        ["todo", "todo", "todo", "doing", "backlog", "backlog"]
    );

    // The asked card says a person sent it; each card that came along has one entry that says why.
    assert_eq!(
        last_reason(&task(home.path(), &base, 2)),
        "A person sent the task to Todo."
    );
    for id in [1, 3] {
        let card = task(home.path(), &base, id);
        let reason = last_reason(&card);
        assert!(reason.contains("as part of the epic's series"), "{reason}");
        let entries = card["history"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| {
                e["reason"]
                    .as_str()
                    .is_some_and(|r| r.contains("epic's series"))
            })
            .count();
        assert_eq!(entries, 1, "card {id}");
    }

    // A retry changes nothing.
    let again = server.write(
        "POST",
        &format!("{base}/tasks/send"),
        Some(&json!({"taskIds": [2]}).to_string()),
    );
    assert_eq!(again.json()["changed"], false);
    assert_eq!(again.json()["sent"], json!([]));
    server.stop();
}

#[test]
fn a_card_without_an_epic_goes_alone_and_two_epics_are_counted() {
    let home = fixture();
    let base = format!("/api/projects/{}", project_id(home.path()));
    let server = Running::start(home.path());
    start_card_four(&server, &base);

    let alone = server.write(
        "POST",
        &format!("{base}/tasks/send"),
        Some(&json!({"taskIds": [6]}).to_string()),
    );
    assert_eq!(alone.status, 200, "{}", alone.body);
    assert_eq!(alone.json()["sent"], json!([6]));
    assert_eq!(alone.json()["epics"], json!([]));

    let both = server.write(
        "POST",
        &format!("{base}/tasks/send"),
        Some(&json!({"taskIds": [1, 5]}).to_string()),
    );
    assert_eq!(both.status, 200, "{}", both.body);
    assert_eq!(both.json()["sent"], json!([1, 2, 3, 5]));
    assert_eq!(
        both.json()["epics"],
        json!([{"epicId": "HOTL", "count": 3}, {"epicId": "LATER", "count": 1}])
    );
    let empty = server.write(
        "POST",
        &format!("{base}/tasks/send"),
        Some(r#"{"taskIds":[]}"#),
    );
    assert_eq!(empty.status, 422, "{}", empty.body);
    server.stop();
}

/// The send of one card from the screen goes through the same send as `agboard mv <id> todo`: the
/// card goes alone, and the other Backlog cards of its epic stay.
#[test]
fn a_person_sending_one_card_sends_only_that_card() {
    let home = fixture();
    let base = format!("/api/projects/{}", project_id(home.path()));
    let server = Running::start(home.path());
    start_card_four(&server, &base);

    let one = server.write("POST", &format!("{base}/tasks/2/send"), Some("{}"));
    assert_eq!(one.status, 200, "{}", one.body);
    assert_eq!(one.json()["sent"], json!([2]));
    assert_eq!(one.json()["changed"], true);
    assert_eq!(one.json()["task"]["taskStatus"], "todo");
    assert_eq!(
        last_reason(&task(home.path(), &base, 2)),
        "A person sent the task to Todo."
    );
    for id in [1, 3] {
        assert_eq!(
            task(home.path(), &base, id)["taskStatus"],
            "backlog",
            "card {id}"
        );
    }

    let again = server.write("POST", &format!("{base}/tasks/2/send"), Some("{}"));
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(again.json()["sent"], json!([]));
    assert_eq!(again.json()["changed"], false);
    server.stop();
}

/// The reason of an epic send is checked in the store, so the screen's reason meets the same
/// limits as the command line's `--reason`.
#[test]
fn the_screen_reason_of_an_epic_send_is_checked_like_the_command_line() {
    let home = fixture();
    let base = format!("/api/projects/{}", project_id(home.path()));
    let server = Running::start(home.path());
    let long = "x".repeat(10_001);
    let refused = server.write(
        "POST",
        &format!("{base}/epics/LATER/send"),
        Some(&json!({"reason": long}).to_string()),
    );
    assert_eq!(refused.status, 422, "{}", refused.body);
    assert_eq!(refused.code(), "invalid_value");
    assert_eq!(task(home.path(), &base, 5)["taskStatus"], "backlog");

    let sent = server.write(
        "POST",
        &format!("{base}/epics/LATER/send"),
        Some(&json!({"reason": "Start the later work"}).to_string()),
    );
    assert_eq!(sent.status, 200, "{}", sent.body);
    assert_eq!(sent.json()["sent"], json!([5]));
    assert_eq!(
        last_reason(&task(home.path(), &base, 5)),
        "A person sent the task to Todo. Start the later work"
    );
    server.stop();
}

#[test]
fn an_agent_move_sends_only_the_card_it_names() {
    let home = fixture();
    let sent = run(
        home.path(),
        &[
            "mv",
            "1",
            "todo",
            "--actor",
            "ai",
            "--reason",
            "The user said to start it",
        ],
    );
    assert_eq!(sent["task"]["taskStatus"], "todo");
    let base = format!("/api/projects/{}", project_id(home.path()));
    let server = Running::start(home.path());
    start_card_four(&server, &base);
    for id in [2, 3] {
        assert_eq!(
            task(home.path(), &base, id)["taskStatus"],
            "backlog",
            "card {id}"
        );
    }
    server.stop();
}

#[test]
fn a_draft_epic_and_a_draft_card_do_not_come_along() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let at = Utc.with_ymd_and_hms(2026, 11, 29, 0, 0, 0).unwrap();
    let project: ProjectId = store.create_project("Alpha", at).unwrap().id;
    let epic = |id: &str, draft: Option<Draft>| -> EpicId {
        store
            .create_epic(
                &project,
                NewEpic {
                    id: id.into(),
                    name: id.into(),
                    color: None,
                    draft,
                    document: None,
                },
                at,
            )
            .unwrap()
            .id
    };
    let card = |epic: &EpicId, draft: Option<Draft>| -> i64 {
        let id = store
            .create_task_in_backlog(
                &project,
                NewTask {
                    title: "Work".into(),
                    description: WITH_CONDITION.into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft,
                },
                at,
            )
            .unwrap()
            .id;
        store
            .set_task_epic(&project, id, Some(epic), Actor::Human, at)
            .unwrap();
        id
    };
    let open = epic("OPEN", None);
    let drafted = epic("DRAFT", Some(Draft::Human));
    let (a, b, editing) = (
        card(&open, None),
        card(&open, None),
        card(&open, Some(Draft::Human)),
    );
    let (c, d) = (card(&drafted, None), card(&drafted, None));

    let sent = store
        .send_tasks_with_epics(&project, &[a, c], false, at)
        .unwrap();
    assert!(sent.changed);
    // The open epic brings its other card, but not the one a person is editing; the draft epic
    // brings nothing, so only the card that was asked for goes.
    assert_eq!(sent.value.sent, vec![a, b, c]);
    assert_eq!(
        store.task(&project, editing).unwrap().task_status.as_str(),
        "backlog"
    );
    assert_eq!(
        store.task(&project, d).unwrap().task_status.as_str(),
        "backlog"
    );

    // Asking for the card a person is editing is refused and nothing moves.
    let refused = store.send_tasks_with_epics(&project, &[d, editing], false, at);
    assert!(refused.is_err());
    assert_eq!(
        store.task(&project, d).unwrap().task_status.as_str(),
        "backlog"
    );
}

/// Card 4 is HOTL's card that a person already started: it is in Doing and must stay there.
fn start_card_four(server: &Running, base: &str) {
    let moved = server.write(
        "POST",
        &format!("{base}/tasks/4/move"),
        Some(r#"{"taskStatus":"doing"}"#),
    );
    assert_eq!(moved.status, 200, "{}", moved.body);
}
