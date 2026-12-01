//! Editing a TASK replaces its text while keeping the latest Markdown history.

mod common;

use std::str::FromStr;

use chrono::{TimeZone, Utc};
use common::{connect_default_agent, demo_project, json_ok, rap, rap_with_connection};
use remote_agent_project::domain::{Actor, ChangeContext, Column, ProjectId};
use remote_agent_project::file_store::{FileStore, TaskTextParts, frontmatter::AcceptanceItem};

fn project_id(home: &std::path::Path) -> ProjectId {
    ProjectId::from_str(
        json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
            .as_str()
            .unwrap(),
    )
    .unwrap()
}

#[test]
fn body_only_draft_edit_uses_latest_markdown_acceptance_and_history() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let project = project_id(home.path());
    let files = FileStore::open(&home.path().join("shared"));
    let now = Utc.with_ymd_and_hms(2026, 10, 14, 12, 0, 0).unwrap();

    files
        .edit_task_parts(
            &project,
            1,
            None,
            TaskTextParts {
                body: None,
                acceptance: Some(&[AcceptanceItem {
                    id: "AC-1".into(),
                    text: "Keep the latest condition".into(),
                    done: false,
                }]),
                ..Default::default()
            },
            now,
        )
        .unwrap();
    files
        .set_draft(
            &project,
            1,
            Some(remote_agent_project::domain::Draft::Human),
            false,
            now,
        )
        .unwrap();
    let moved = files
        .move_work_task_for_user(
            &project,
            1,
            Column::Todo,
            ChangeContext {
                actor: Actor::Human,
                reason: "Reprioritized during editing".into(),
            },
            now + chrono::Duration::seconds(1),
        )
        .unwrap();
    let status_history = moved.value.history.clone();

    let edited = files
        .edit_draft_task_parts(
            &project,
            1,
            None,
            TaskTextParts {
                body: Some("Edited body while the draft was open.\n"),
                acceptance: None,
                ..Default::default()
            },
            false,
            now + chrono::Duration::seconds(2),
        )
        .unwrap();
    assert_eq!(edited.value.body, "Edited body while the draft was open.\n");
    assert_eq!(edited.value.task_status, Column::Todo);
    assert_eq!(edited.value.acceptance[0].text, "Keep the latest condition");
    assert_eq!(edited.value.history, status_history);
}

#[test]
fn cli_file_replacement_without_history_keeps_current_history() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let secret = connect_default_agent(home.path(), "Demo");
    let initial = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    let original = initial["task"]["description"].as_str().unwrap();
    let replacement = home.path().join("replacement.md");
    std::fs::write(
        &replacement,
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\nEdited by CLI\n",
    )
    .unwrap();

    let (_, _, err) = rap_with_connection(
        home.path(),
        &secret,
        &[
            "--project",
            "Demo",
            "mv",
            "1",
            "todo",
            "--actor",
            "human",
            "--reason",
            "Changed priority",
        ],
    );
    assert!(err.is_empty(), "{err}");
    let before_edit = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    let history = before_edit["task"]["history"].clone();
    let path = replacement.to_str().unwrap();
    let (code, _, error) = rap(
        home.path(),
        &["--project", "Demo", "edit", "1", "--desc-file", path],
    );
    assert_eq!(code, 0, "{error}");

    let after = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    assert_eq!(after["task"]["history"], history);
    assert_eq!(after["task"]["body"], "Edited by CLI");

    let (_, _, err) = rap_with_connection(
        home.path(),
        &secret,
        &[
            "--project",
            "Demo",
            "mv",
            "1",
            "doing",
            "--actor",
            "human",
            "--reason",
            "Moved after the editor loaded",
        ],
    );
    assert!(err.is_empty(), "{err}");
    let with_new_status = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    let latest_history = with_new_status["task"]["history"].clone();
    let stale_file = home.path().join("stale.md");
    std::fs::write(&stale_file, original).unwrap();
    let stale_path = stale_file.to_str().unwrap();
    let (code, _, error) = rap_with_connection(
        home.path(),
        &secret,
        &["--project", "Demo", "edit", "1", "--desc-file", stale_path],
    );
    assert_eq!(code, 0, "{error}");
    let after_stale_edit = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    assert_eq!(after_stale_edit["task"]["history"], latest_history);
}

#[test]
fn cli_edit_refuses_invalid_history_without_rewriting_task_markdown() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let shared = json_ok(home.path(), &["--project", "Demo", "workspace", "--json"]);
    let md = std::path::Path::new(shared["tasks"].as_str().unwrap()).join("1/TASK.md");
    let original = std::fs::read_to_string(&md).unwrap();
    let invalid = original.replace(
        "reason: Created task in Todo with agent idle.",
        "reason: []",
    );
    assert_ne!(invalid, original, "fixture must contain a creation reason");
    std::fs::write(&md, &invalid).unwrap();
    let (code, _, err) = rap(
        home.path(),
        &[
            "--json",
            "--project",
            "Demo",
            "edit",
            "1",
            "--desc",
            "replacement",
        ],
    );
    assert_ne!(code, 0);
    assert!(err.contains("file_invalid"), "{err}");
    assert_eq!(std::fs::read_to_string(md).unwrap(), invalid);
}

#[test]
fn rejected_finalize_keeps_the_draft_body_and_history_unchanged() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let project = project_id(home.path());
    let files = FileStore::open(&home.path().join("shared"));
    let now = Utc.with_ymd_and_hms(2026, 10, 14, 13, 0, 0).unwrap();
    files
        .set_draft(
            &project,
            1,
            Some(remote_agent_project::domain::Draft::Human),
            false,
            now,
        )
        .unwrap();
    let before = files.task(&project, 1).unwrap();
    let invalid_acceptance = [
        AcceptanceItem {
            id: "AC-1".into(),
            text: "First".into(),
            done: false,
        },
        AcceptanceItem {
            id: "AC-1".into(),
            text: "Duplicate".into(),
            done: false,
        },
    ];

    let error = files
        .edit_draft_task_parts(
            &project,
            1,
            None,
            TaskTextParts {
                body: Some("This must not be saved.\n"),
                acceptance: Some(&invalid_acceptance),
                ..Default::default()
            },
            true,
            now + chrono::Duration::seconds(1),
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            remote_agent_project::error::CliError::FileInvalid { .. }
        ),
        "{error:?}"
    );
    let after = files.task(&project, 1).unwrap();
    assert!(after.draft.is_some());
    assert_eq!(after.body, before.body);
    assert_eq!(after.history, before.history);
}
