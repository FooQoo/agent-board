//! Simple-request creation over the existing multipart task endpoint. A simple request carries
//! no acceptance conditions, and an AI card needs one before it can start, so every request that
//! passes validation is refused and publishes nothing.

mod common;

use std::path::Path;

use common::{Reply, Running, demo_project, multipart, png, run_cli};
use serde_json::{Value, json};

const BOUNDARY: &str = "agboard-simple-request";
fn project_id(home: &Path) -> String {
    common::json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn task_count(server: &Running, pid: &str) -> usize {
    let reply = server.get(&format!("/api/projects/{pid}/summary"));
    assert_eq!(reply.status, 200, "{}", reply.body);
    serde_json::from_str::<Value>(&reply.body).unwrap()["tasks"]
        .as_array()
        .unwrap()
        .len()
}

fn send(server: &Running, pid: &str, text: &str, epic_id: Option<&str>, image: bool) -> Reply {
    let images = if image { vec![png()] } else { vec![] };
    send_images(server, pid, text, epic_id, images)
}

fn send_images(
    server: &Running,
    pid: &str,
    text: &str,
    epic_id: Option<&str>,
    images: Vec<Vec<u8>>,
) -> Reply {
    let mut metadata = json!({
        "requestKind": "simple",
        "description": text,
    });
    if let Some(epic_id) = epic_id {
        metadata["epicId"] = json!(epic_id);
    }
    let attachment_meta: Vec<_> = images
        .iter()
        .enumerate()
        .map(|(index, _)| json!({"id": format!("{:032x}", index + 1), "name": format!("note-{}.png", index + 1)}))
        .collect();
    metadata["attachments"] = json!(attachment_meta);
    let metadata = metadata.to_string();
    let filenames: Vec<_> = images
        .into_iter()
        .enumerate()
        .map(|(index, bytes)| (format!("note-{}.png", index + 1), bytes))
        .collect();
    let parts: Vec<_> = filenames
        .iter()
        .map(|(filename, bytes)| ("file", filename.as_str(), bytes.as_slice()))
        .collect();
    let body = multipart(BOUNDARY, &[("metadata", &metadata)], &parts);
    server.write_multipart(
        "POST",
        &format!("/api/projects/{pid}/tasks/multipart"),
        body,
        BOUNDARY,
    )
}

/// The request is refused because the card would have no acceptance condition.
fn assert_refused(reply: &Reply) {
    assert_eq!(reply.status, 409, "{}", reply.body);
    assert_eq!(reply.code(), "acceptance_required", "{}", reply.body);
}

#[test]
fn a_simple_request_for_an_existing_epic_is_refused_without_conditions() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "add",
            "TASK-LISTEN",
            "--name",
            "Task listening",
            "--actor",
            "ai",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let pid = project_id(home.path());
    let server = Running::start(home.path());

    let before = task_count(&server, &pid);
    assert_refused(&send(&server, &pid, "Request", Some("TASK-LISTEN"), false));
    assert_eq!(task_count(&server, &pid), before);
}

#[test]
fn a_simple_request_with_images_is_refused_and_each_submission_publishes_nothing() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let before = task_count(&server, &pid);

    let images = vec![png(), png()];
    for _ in 0..2 {
        assert_refused(&send_images(
            &server,
            &pid,
            "Build the thing\nDetails",
            None,
            images.clone(),
        ));
        assert_eq!(task_count(&server, &pid), before);
    }
}

#[test]
fn a_legacy_task_parse_problem_does_not_hide_the_refusal_of_a_simple_request() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let legacy_task = home
        .path()
        .join("shared")
        .join("projects")
        .join(&pid)
        .join("tasks/1/task.json");
    let mut metadata: Value =
        serde_json::from_slice(&task_record::read(&legacy_task).unwrap()).unwrap();
    metadata["cardStatus"] = json!("doing");
    task_record::write(&legacy_task, serde_json::to_vec_pretty(&metadata).unwrap()).unwrap();

    let server = Running::start(home.path());
    assert_refused(&send(&server, &pid, "A new request", None, false));

    let board = server.get(&format!("/api/projects/{pid}/summary"));
    assert_eq!(board.status, 200, "{}", board.body);
    let board: Value = serde_json::from_str(&board.body).unwrap();
    assert!(board["problems"].as_array().unwrap().iter().any(|problem| {
        problem["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("tasks/1/task.json"))
    }));
}

#[test]
fn an_invalid_image_is_rejected_before_the_condition_check_and_publishes_nothing() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let before = task_count(&server, &pid);

    let invalid = send_images(
        &server,
        &pid,
        "Request",
        None,
        vec![b"not an image".to_vec()],
    );
    assert_eq!(invalid.status, 422, "{}", invalid.body);
    assert_eq!(task_count(&server, &pid), before);

    // A valid retry passes the image checks and meets the rule about conditions instead.
    assert_refused(&send(&server, &pid, "Request", None, true));
    assert_eq!(task_count(&server, &pid), before);
}

#[test]
fn an_oversized_image_is_rejected_without_publishing_a_task() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let before = task_count(&server, &pid);
    let too_large = vec![0; board_core::domain::MAX_ATTACHMENT_BYTES + 1];

    let reply = send_images(&server, &pid, "Request", None, vec![too_large]);
    assert_eq!(reply.status, 422, "{}", reply.body);
    assert_eq!(task_count(&server, &pid), before);
}

#[test]
fn repeated_and_simultaneous_simple_requests_are_all_refused() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let before = task_count(&server, &pid);

    assert_refused(&send(&server, &pid, "First", None, false));
    assert_refused(&send(&server, &pid, "First", None, false));

    let (first, second) = std::thread::scope(|scope| {
        let one = scope.spawn(|| send(&server, &pid, "Concurrent", None, false));
        let two = scope.spawn(|| send(&server, &pid, "Concurrent", None, false));
        (one.join().unwrap(), two.join().unwrap())
    });
    assert_refused(&first);
    assert_refused(&second);
    assert_eq!(task_count(&server, &pid), before);
}

#[test]
fn a_deleted_epic_is_rejected_before_any_task_is_visible() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let before = task_count(&server, &pid);

    let reply = send(&server, &pid, "Request", Some("TASK-NOT-FOUND"), false);
    assert_eq!(reply.status, 404, "{}", reply.body);
    assert_eq!(task_count(&server, &pid), before);
}

#[path = "support/task_record.rs"]
mod task_record;
