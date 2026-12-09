//! External providers in the agent registry and on the wire: the tool `external:<id>` is
//! accepted while the provider is registered, a broken registry never gets in the way
//! of the built-in tools, and `GET /api/providers` lists what the tool picker needs.

mod common;

use board_core::business::store::FileStore;
use chrono::Utc;
use common::Running;

fn board(home: &std::path::Path) -> (FileStore, board_core::domain::ProjectId) {
    let store = FileStore::open(&home.join("shared"));
    let project = store.create_project("Alpha", Utc::now()).unwrap().id;
    (store, project)
}

fn write_registry(home: &std::path::Path, text: &str) {
    board_core::foundation::database::documents::put_for_test(
        &board_core::foundation::database::documents::database_in(home),
        "providers",
        text,
    );
}

#[test]
fn an_agent_may_use_a_registered_external_provider_as_its_tool() {
    let home = tempfile::tempdir().unwrap();
    let (store, project) = board(home.path());
    let register = |tool: &str| {
        store.register_agent(
            &project,
            tool,
            board_core::business::store::AgentRoles::NONE,
            Some(tool),
            Utc::now(),
        )
    };
    // Nothing is registered yet.
    assert!(register("external:example-agent").is_err());
    write_registry(
        home.path(),
        r#"[{"id":"example-agent","label":"Example Agent","command":"example-agent","args":["acp"]}]"#,
    );
    let agent = register("external:example-agent").unwrap();
    assert_eq!(agent.tool.as_deref(), Some("external:example-agent"));
    // The built-in tools stay, and another id is still refused.
    assert!(register("codex").is_ok());
    assert!(register("claude-code").is_ok());
    assert!(register("external:other").is_err());
    assert!(register("example-agent").is_err());
}

#[test]
fn a_broken_registry_does_not_stop_the_built_in_tools() {
    let home = tempfile::tempdir().unwrap();
    let (store, project) = board(home.path());
    for text in [
        "{ not json",
        "[1, 2, 3]",
        r#"[{"id":"codex","command":"x"},{"id":"claude-code","command":"x"}]"#,
        r#"[{"id":"a","command":"x"},{"id":"a","command":"y"}]"#,
    ] {
        write_registry(home.path(), text);
        let name = format!("Agent {}", text.len());
        assert!(
            store
                .register_agent(
                    &project,
                    &name,
                    board_core::business::store::AgentRoles::NONE,
                    Some("codex"),
                    Utc::now()
                )
                .is_ok(),
            "{text}"
        );
    }
    // The reserved ids are never taken as external providers.
    write_registry(home.path(), r#"[{"id":"codex","command":"x"}]"#);
    assert!(
        store
            .register_agent(
                &project,
                "Reserved",
                board_core::business::store::AgentRoles::NONE,
                Some("external:codex"),
                Utc::now()
            )
            .is_err()
    );
}

#[test]
fn the_endpoint_lists_the_registered_providers_without_their_commands() {
    let home = tempfile::tempdir().unwrap();
    let server = Running::start(home.path());
    let reply = server.get("/api/providers");
    assert_eq!(reply.status, 200);
    assert_eq!(reply.json()["providers"].as_array().unwrap().len(), 0);

    write_registry(
        home.path(),
        r#"[{"id":"example-agent","label":"Example Agent","command":"/secret/path","args":["--token","abc"],"env":{"KEY":"value"},"future":1},
            {"id":"broken"},
            {"id":"codex","command":"x"}]"#,
    );
    let reply = server.get("/api/providers");
    assert_eq!(reply.status, 200);
    let json = reply.json();
    let providers = json["providers"].as_array().unwrap();
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0]["id"], "example-agent");
    assert_eq!(providers[0]["label"], "Example Agent");
    assert_eq!(providers[0]["tool"], "external:example-agent");
    assert_eq!(providers[0]["autoApproveArgs"], serde_json::json!([]));
    assert!(!reply.body.contains("secret"), "{}", reply.body);
    assert!(!reply.body.contains("abc"), "{}", reply.body);

    // An argument that approves everything is named, so the screen can warn about it.
    write_registry(
        home.path(),
        r#"[{"id":"risky","label":"Risky","command":"x","args":["acp","--yolo"]}]"#,
    );
    let json = server.get("/api/providers").json();
    assert_eq!(
        json["providers"][0]["autoApproveArgs"],
        serde_json::json!(["--yolo"])
    );
    server.stop();
}
