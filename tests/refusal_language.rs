//! The reason of a refused operation follows the board's saved language on the page, while the
//! code, the message, and every reason in English stay as they are.

mod common;

use board_core::file_store::FileStore;
use common::{Running, demo_project};
use serde_json::json;

fn project_id(home: &std::path::Path) -> String {
    FileStore::open(&home.join("shared"))
        .project_by_name("Demo")
        .unwrap()
        .id
        .to_string()
}

fn refuse(server: &Running, project: &str) -> serde_json::Value {
    let reply = server.write(
        "POST",
        &format!("/api/projects/{project}/tasks/999/agent-status"),
        Some(&json!({"agentStatus": "running"}).to_string()),
    );
    assert_eq!(reply.status, 404, "{}", reply.body);
    reply.json()
}

fn invalid_id(server: &Running, project: &str) -> serde_json::Value {
    let reply = server.write(
        "POST",
        &format!("/api/projects/{project}/tasks/abc/reorder"),
        Some(&json!({"beforeId": null}).to_string()),
    );
    assert_eq!(reply.status, 404, "{}", reply.body);
    reply.json()
}

#[test]
fn a_board_saved_in_japanese_shows_the_reason_in_japanese() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let project = project_id(home.path());
    let server = Running::start(home.path());

    let english = refuse(&server, &project);
    assert_eq!(english["error"]["code"], "task_not_found");
    assert_eq!(
        english["error"]["reason"],
        "No task has ID 999. Run \"agboard ls\" to see the tasks."
    );
    assert_eq!(
        invalid_id(&server, &project)["error"]["reason"],
        "Task ID is invalid."
    );

    let saved = server.write(
        "PUT",
        "/api/preferences",
        Some(&json!({"locale": "ja"}).to_string()),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);

    let japanese = refuse(&server, &project);
    assert_eq!(japanese["error"]["code"], english["error"]["code"]);
    assert_eq!(japanese["error"]["message"], english["error"]["message"]);
    assert_eq!(
        japanese["error"]["reason"],
        "ID が 999 のタスクはありません。\"agboard ls\" でタスクの一覧を確かめてください。"
    );
    assert_eq!(
        invalid_id(&server, &project)["error"]["reason"],
        "タスク ID が正しくありません。"
    );

    // A request that carries the `agboard` command's header keeps English.
    let mut headers = server.page_headers(&server.token());
    headers.push(("X-Agboard-Cli".into(), "x".into()));
    let program = server.request(
        "POST",
        &format!("/api/projects/{project}/tasks/abc/reorder"),
        Some(&json!({"beforeId": null}).to_string()),
        &headers,
        Some("application/json"),
    );
    assert_eq!(program.json()["error"]["reason"], "Task ID is invalid.");
    server.stop();
}
