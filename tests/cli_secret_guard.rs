//! The `agboard` command's secret (`cli-secret` in the data area) opens only the request route, and
//! there only a request that asks for planning: no plain request, no note, no stop, and no other
//! route. A wrong secret is refused, and the file goes when the server stops.

mod common;

use std::os::unix::fs::PermissionsExt;

use board_core::business::store::FileStore;
use common::{Running, demo_project, multipart};

const BOUNDARY: &str = "agboard-cli-guard";

#[test]
fn the_cli_secret_only_opens_planning_a_request() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    demo_project(home);
    let project = FileStore::open(&home.join("shared"))
        .project_by_name("Demo")
        .unwrap()
        .id
        .to_string();
    let server = Running::start(home);

    let file = home.join("cli-secret");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let secret = std::fs::read_to_string(&file).unwrap();
    assert_eq!(secret.len(), 64);
    assert_ne!(secret, server.token());

    let requests = format!("/api/projects/{project}/messages/requests");
    let send = |secret: &str, fields: &[(&str, &str)]| {
        server.request_bytes(
            "POST",
            &requests,
            multipart(BOUNDARY, fields, &[]),
            &[("X-Agboard-Cli".to_owned(), secret.to_owned())],
            Some(&format!("multipart/form-data; boundary={BOUNDARY}")),
        )
    };

    // A wrong secret, a plain request, a note, and a stop are refused before anything is saved.
    for (key, fields) in [
        ("wrong", vec![("text", "Plan it."), ("plan", "true")]),
        (secret.as_str(), vec![("text", "Only save it.")]),
        (
            secret.as_str(),
            vec![("text", "A note."), ("targetTaskId", "1")],
        ),
        (
            secret.as_str(),
            vec![("targetTaskId", "1"), ("stop", "true")],
        ),
    ] {
        let reply = send(key, &fields);
        assert_eq!(reply.status, 403, "{fields:?}: {}", reply.body);
    }
    let listed = server.get(&format!("/api/projects/{project}/messages?status=all"));
    assert_eq!(listed.json()["messages"].as_array().unwrap().len(), 0);

    // Planning passes the guard; the demo project's planning agent has no tool, so the route
    // itself refuses it with the reason.
    let planned = send(&secret, &[("text", "Plan it."), ("plan", "true")]);
    assert_eq!(planned.status, 409, "{}", planned.body);

    // No other route opens with the secret.
    let other = server.request(
        "POST",
        &format!("/api/projects/{project}/tasks/1/run"),
        Some("{}"),
        &[("X-Agboard-Cli".to_owned(), secret.clone())],
        Some("application/json"),
    );
    assert_eq!(other.status, 403, "{}", other.body);

    server.stop();
    assert!(!file.exists());
}
