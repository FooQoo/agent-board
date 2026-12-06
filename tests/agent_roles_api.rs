//! Agent roles over HTTP and the command line: registering with roles, taking a role from any
//! agent, and `agent ls`. No agent is a stored default of a role.

mod common;

use board_core::business::store::FileStore;
use common::{Running, demo_project, run_cli};

fn project_id(home: &std::path::Path) -> String {
    FileStore::open(&home.join("shared"))
        .project_by_name("Demo")
        .unwrap()
        .id
        .to_string()
}

#[test]
fn roles_move_freely_over_http_and_no_agent_is_marked_as_a_default() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let agents = format!("/api/projects/{pid}/agents");

    // The first agent came with the first AI card, with both roles.
    let listed = server.get(&agents).json();
    let first = &listed["agents"][0];
    assert_eq!(first["roles"]["planning"], true, "{listed}");
    assert_eq!(first["roles"]["execution"], true);
    assert!(first.get("isPlanningDefault").is_none() && first.get("isExecutionDefault").is_none());
    assert!(first.get("role").is_none() && first.get("isDefault").is_none());
    let first_id = first["id"].as_str().unwrap().to_owned();

    let created = server.write(
        "POST",
        &agents,
        Some(r#"{"name":"Planner","roles":{"planning":true}}"#),
    );
    assert_eq!(created.status, 201, "{}", created.body);
    let planner = created.json()["agent"].clone();
    assert_eq!(planner["roles"]["execution"], false);
    let planner_id = planner["id"].as_str().unwrap().to_owned();

    // The first agent drops the planning role; nothing refuses it.
    let first_path = format!("{agents}/{first_id}");
    let dropped = server.write(
        "PATCH",
        &first_path,
        Some(r#"{"roles":{"planning":false,"execution":true}}"#),
    );
    assert_eq!(dropped.status, 200, "{}", dropped.body);
    // There is no route that stores a default.
    let gone = server.write(
        "PUT",
        &format!("{agents}/defaults"),
        Some(&format!(r#"{{"planning":"{planner_id}"}}"#)),
    );
    assert_ne!(gone.status, 200, "{}", gone.body);

    // The command line shows the roles and no default.
    let (code, out, err) = run_cli(home.path(), &["--project", "Demo", "agent", "ls"]);
    assert_eq!(code, 0, "{err}");
    let line_of = |id: &str| {
        out.lines()
            .find(|line| line.starts_with(&format!("{id} ")))
            .unwrap_or_else(|| panic!("{id} is not listed: {out}"))
            .to_owned()
    };
    assert!(line_of(&first_id).contains("  execution  "), "{out}");
    assert!(line_of(&planner_id).contains("  planning  "), "{out}");
    assert!(!out.contains("default"), "{out}");
    let (code, out, err) = run_cli(home.path(), &["--project", "Demo", "agent", "ls", "--json"]);
    assert_eq!(code, 0, "{err}");
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    let planner = json["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == planner_id.as_str())
        .unwrap();
    assert_eq!(planner["roles"]["planning"], true);
    assert!(
        !out.contains("\"role\"") && !out.contains("isDefault") && !out.contains("Default"),
        "{out}"
    );
    server.stop();
}

#[test]
fn the_session_limit_defaults_to_three_and_only_accepts_positive_integers() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let agents = format!("/api/projects/{pid}/agents");
    let listed = server.get(&agents).json();
    let first = &listed["agents"][0];
    assert_eq!(first["maxSessions"], 3);
    let path = format!("{agents}/{}", first["id"].as_str().unwrap());
    for invalid in ["0", "-1", "2.5", "null"] {
        let response = server.write(
            "PATCH",
            &path,
            Some(&format!(r#"{{"maxSessions": {invalid}}}"#)),
        );
        assert_eq!(response.status, 422, "{}", response.body);
    }
    let response = server.write("PATCH", &path, Some(r#"{"maxSessions":1}"#));
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(response.json()["agent"]["maxSessions"], 1);
    assert_eq!(server.get(&agents).json()["agents"][0]["maxSessions"], 1);
}
