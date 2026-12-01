//! Agent roles over HTTP and the command line: registering with roles, choosing the default of
//! each role, the reasons a default refuses to lose its role or be deleted, and `agent ls`.

mod common;

use common::{Running, demo_project, rap};
use remote_agent_project::file_store::FileStore;

fn project_id(home: &std::path::Path) -> String {
    FileStore::open(&home.join("shared"))
        .project_by_name("Demo")
        .unwrap()
        .id
        .to_string()
}

#[test]
fn the_defaults_move_over_http_and_a_default_keeps_its_role() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let agents = format!("/api/projects/{pid}/agents");

    // The first agent came with the first AI card: both roles, the default of both.
    let listed = server.get(&agents).json();
    let first = &listed["agents"][0];
    assert_eq!(first["roles"]["planning"], true, "{listed}");
    assert_eq!(first["roles"]["execution"], true);
    assert_eq!(first["isPlanningDefault"], true);
    assert_eq!(first["isExecutionDefault"], true);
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
    assert_eq!(planner["isPlanningDefault"], false);
    let planner_id = planner["id"].as_str().unwrap().to_owned();

    // A default cannot lose its role or be deleted; an agent without the role cannot be one.
    let first_path = format!("{agents}/{first_id}");
    let refused = server.write(
        "PATCH",
        &first_path,
        Some(r#"{"roles":{"planning":false,"execution":true}}"#),
    );
    assert_eq!(refused.status, 422, "{}", refused.body);
    assert!(
        refused.body.contains("planning default"),
        "{}",
        refused.body
    );
    let refused = server.write("DELETE", &first_path, None);
    assert_eq!(refused.status, 422, "{}", refused.body);
    let defaults = format!("{agents}/defaults");
    let refused = server.write(
        "PUT",
        &defaults,
        Some(&format!(r#"{{"execution":"{planner_id}"}}"#)),
    );
    assert_eq!(refused.status, 422, "{}", refused.body);

    // Hand the planning default over; the first agent may then drop the role.
    let moved = server.write(
        "PUT",
        &defaults,
        Some(&format!(r#"{{"planning":"{planner_id}"}}"#)),
    );
    assert_eq!(moved.status, 200, "{}", moved.body);
    let list = moved.json()["agents"].as_array().unwrap().clone();
    let of = |id: &str| list.iter().find(|a| a["id"] == id).unwrap().clone();
    assert_eq!(of(&planner_id)["isPlanningDefault"], true);
    assert_eq!(of(&first_id)["isPlanningDefault"], false);
    assert_eq!(of(&first_id)["isExecutionDefault"], true);
    let dropped = server.write(
        "PATCH",
        &first_path,
        Some(r#"{"roles":{"planning":false,"execution":true}}"#),
    );
    assert_eq!(dropped.status, 200, "{}", dropped.body);

    // The command line shows the roles and the defaults.
    let (code, out, err) = rap(home.path(), &["--project", "Demo", "agent", "ls"]);
    assert_eq!(code, 0, "{err}");
    let line_of = |id: &str| {
        out.lines()
            .find(|line| line.starts_with(&format!("{id} ")))
            .unwrap_or_else(|| panic!("{id} is not listed: {out}"))
            .to_owned()
    };
    assert!(line_of(&first_id).contains("  execution  "), "{out}");
    assert!(line_of(&first_id).ends_with("(execution default)"), "{out}");
    assert!(line_of(&planner_id).contains("  planning  "), "{out}");
    assert!(
        line_of(&planner_id).ends_with("(planning default)"),
        "{out}"
    );
    let (code, out, err) = rap(home.path(), &["--project", "Demo", "agent", "ls", "--json"]);
    assert_eq!(code, 0, "{err}");
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    let planner = json["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == planner_id.as_str())
        .unwrap();
    assert_eq!(planner["roles"]["planning"], true);
    assert_eq!(planner["isPlanningDefault"], true);
    assert_eq!(planner["isExecutionDefault"], false);
    assert!(
        !out.contains("\"role\"") && !out.contains("isDefault"),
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
