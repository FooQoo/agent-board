//! A request without a target card starts a planning session of the project's planning default:
//! it is refused with a reason while that agent has no tool, otherwise the request is accepted
//! for the session, the session (a stand-in `claude` script on `PATH`) asks and registers an
//! epic and Backlog tasks with `rap`, and the request's detail shows what it created. The
//! stand-in changes the process environment, so this test lives in its own binary.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{Running, demo_project};
use remote_agent_project::file_store::FileStore;
use serde_json::Value;

fn send_plan(server: &Running, project: &str, text: &str) -> common::Reply {
    let body = common::multipart("b0und", &[("text", text), ("plan", "true")], &[]);
    server.write_multipart(
        "POST",
        &format!("/api/projects/{project}/messages/requests"),
        body,
        "b0und",
    )
}

fn wait_for_end(server: &Running, project: &str, id: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let shown = server.get(&format!("/api/projects/{project}/messages/{id}"));
        let json = shown.json();
        if json["plan"]["state"] == "ended" {
            return json;
        }
        assert!(Instant::now() < deadline, "the plan did not end: {json}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let script = bin.join("claude");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             printf 'START %s\\n' \"$*\" >> \"{out}/args.txt\"\n\
             echo \"secret=${{RAP_CONNECTION_SECRET:+set}} cwd=$(pwd)\" >> \"{out}/env.txt\"\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"plan-session\"}}'\n\
             export RAP_HOME=\"{home}\" RAP_AUTOSTART=0 RAP_WATCH=poll\n\
             A=\"{rap} --project Demo\"\n\
             $A message ask --actor ai --no-wait --questions-json '{{\"questions\":[{{\"body\":\"Which scope?\"}}]}}' >> \"{out}/ask.txt\" 2>&1\n\
             $A epic add PLAN-E --name 'Planned epic' --actor ai >> \"{out}/cmd.txt\" 2>&1\n\
             $A add First --assignee ai --actor ai --backlog --epic PLAN-E >> \"{out}/cmd.txt\" 2>&1\n\
             $A add Second --assignee ai --actor ai --backlog --epic PLAN-E >> \"{out}/cmd.txt\" 2>&1\n\
             $A epic edit PLAN-E --waves 2 3 >> \"{out}/cmd.txt\" 2>&1\n\
             echo '{{\"type\":\"result\",\"subtype\":\"success\"}}'\n",
            out = out.display(),
            home = home.display(),
            rap = env!("CARGO_BIN_EXE_rap"),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_request_without_a_card_is_planned_by_the_default_agent_into_the_backlog() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let bin = root.path().join("bin");
    let out = root.path().join("out");
    for dir in [&home, &bin, &out] {
        fs::create_dir(dir).unwrap();
    }
    demo_project(&home);
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    let pid = project.to_string();
    let planner = store.planning_agent(&project).unwrap();
    assert!(
        matches!(
            planner,
            remote_agent_project::file_store::PlanningAgent::NoTool { .. }
        ),
        "no tool yet: {planner:?}"
    );

    write_stand_in(&bin, &out, &home);
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };
    let server = Running::start(&home);

    // 1. No tool on the planning default: refused with a reason, and nothing is saved.
    let refused = send_plan(&server, &pid, "Add an export feature.");
    assert_eq!(refused.status, 409, "{}", refused.body);
    assert!(
        refused.json()["error"]
            .as_str()
            .unwrap()
            .contains("no tool")
    );
    let listed = server.get(&format!(
        "/api/projects/{pid}/messages?status=open&type=request"
    ));
    assert_eq!(listed.json()["messages"].as_array().unwrap().len(), 0);

    // 2. With a tool: the request is accepted for the plan session, which ends on its own.
    let agent = store.list_agents(&project).unwrap().remove(0);
    store
        .update_agent(&project, &agent.id, None, None, Some("claude-code"), None)
        .unwrap();
    let started = send_plan(&server, &pid, "Add an export feature.");
    assert_eq!(started.status, 201, "{}", started.body);
    assert_eq!(started.json()["planStarted"], true);
    let id = started.json()["request"]["id"].as_str().unwrap().to_owned();

    let shown = wait_for_end(&server, &pid, &id);
    assert_eq!(shown["request"]["status"], "accepted");
    assert_eq!(shown["plan"]["exitCode"], 0);
    let created = &shown["plan"]["created"];
    let epics: Vec<_> = created["epics"].as_array().unwrap().iter().collect();
    assert_eq!(epics.len(), 1, "{created}");
    assert_eq!(epics[0]["id"], "PLAN-E");
    let tasks = created["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2, "{created}");
    assert!(
        tasks.iter().all(|t| t["taskStatus"] == "backlog"),
        "{created}"
    );

    //    The request stays in the Messages list with the outcome: the epic and its cards.
    let deadline = Instant::now() + Duration::from_secs(30);
    let listed = loop {
        let summary = server.get(&format!("/api/projects/{pid}/summary")).json();
        let found = summary["messages"]
            .as_array()
            .and_then(|all| all.iter().find(|m| m["id"] == id.as_str()).cloned());
        if let Some(message) = found.filter(|m| m["plan"]["state"] != "planning") {
            break message;
        }
        assert!(
            Instant::now() < deadline,
            "the outcome was not recorded: {summary}"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(listed["plan"]["state"], "done", "{listed}");
    assert_eq!(listed["plan"]["epicId"], "PLAN-E", "{listed}");
    assert_eq!(
        listed["plan"]["cards"].as_array().unwrap().len(),
        2,
        "{listed}"
    );
    assert_eq!(listed["turn"], "human", "{listed}");
    let detail = server
        .get(&format!("/api/projects/{pid}/messages/{id}"))
        .json();
    assert_eq!(detail["request"]["plan"]["state"], "done", "{detail}");

    // 3. The session ran in plan mode with the board commands, the prompt after `--`, a
    //    connection of its own, and asked its question.
    let args = fs::read_to_string(out.join("args.txt")).unwrap();
    assert_eq!(args.matches("START ").count(), 1, "one start: {args}");
    assert!(args.contains("--permission-mode plan"), "{args}");
    assert!(args.contains("--allowedTools Bash(rap:*)"), "{args}");
    assert!(args.contains("-- # Plan the request"), "{args}");
    assert!(args.contains("--project \"Demo\""), "{args}");
    assert!(
        fs::read_to_string(out.join("env.txt"))
            .unwrap()
            .contains("secret=set")
    );
    assert!(
        fs::read_to_string(out.join("ask.txt"))
            .unwrap()
            .contains("Q-")
    );

    // 4. A second start from the same request is refused, and nothing reached Todo.
    let again = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/{id}/plan"),
        None,
    );
    assert_eq!(again.status, 409, "{}", again.body);
    let board = store.board(&project).unwrap();
    assert!(
        board
            .tasks
            .iter()
            .filter(|t| t.id > 1)
            .all(|t| format!("{:?}", t.task_status) == "Backlog")
    );
    assert_eq!(
        fs::read_to_string(out.join("args.txt"))
            .unwrap()
            .matches("START ")
            .count(),
        1
    );
    server.stop();
}
