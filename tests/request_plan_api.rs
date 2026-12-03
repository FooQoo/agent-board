//! Sending a request with planning from the board or CLI preflights the chosen agent. An
//! accepted request starts a session that can ask and register an epic and Backlog tasks with
//! `agboard`. The stand-in `claude` changes the process environment, so this test is isolated.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::file_store::{AgentRoles, FileStore, SendRequestInput};
use common::{Running, demo_project, json_ok, png, run_cli};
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

fn cli_plan_args<'a>(project: &'a str, text: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "--project",
        project,
        "message",
        "send",
        "--actor",
        "human",
        "--text",
        text,
        "--plan",
        "--json",
    ];
    args.extend_from_slice(extra);
    args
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
             IFS= read -r first\n\
             printf '%s\\n' \"$first\" >> \"{out}/stdin.txt\"\n\
             printf 'START %s\\n' \"$*\" >> \"{out}/args.txt\"\n\
             echo \"secret=${{AGBOARD_CONNECTION_SECRET:+set}} cwd=$(pwd)\" >> \"{out}/env.txt\"\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"plan-session\"}}'\n\
             export AGBOARD_HOME=\"{home}\" AGBOARD_AUTOSTART=0 AGBOARD_WATCH=poll\n\
             A=\"{agboard} --project Demo\"\n\
             if [ ! -f \"{out}/cmd.txt\" ]; then\n\
             $A message ask --actor ai --no-wait --kind decision --questions-json '{{\"questions\":[{{\"body\":\"Which scope?\",\"choices\":[{{\"id\":\"a\",\"label\":\"A\"}},{{\"id\":\"b\",\"label\":\"B\"}}]}}]}}' >> \"{out}/ask.txt\" 2>&1\n\
             $A epic add PLAN-E --name 'Planned epic' --actor ai >> \"{out}/cmd.txt\" 2>&1\n\
             $A add First --assignee ai --actor ai --backlog --epic PLAN-E >> \"{out}/cmd.txt\" 2>&1\n\
             $A add Second --assignee ai --actor ai --backlog --epic PLAN-E >> \"{out}/cmd.txt\" 2>&1\n\
             $A epic edit PLAN-E --waves 2 3 >> \"{out}/cmd.txt\" 2>&1\n\
             elif [ ! -f \"{out}/cmd2.txt\" ]; then\n\
             $A add Third --assignee ai --actor ai --backlog >> \"{out}/cmd2.txt\" 2>&1\n\
             fi\n\
             echo '{{\"type\":\"result\",\"subtype\":\"success\"}}'\n",
            out = out.display(),
            home = home.display(),
            agboard = env!("CARGO_BIN_EXE_agboard"),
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
    let (code, _, err) = run_cli(&home, &["project", "create", "No planner"]);
    assert_eq!(code, 0, "{err}");
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    let pid = project.to_string();
    let planner = store.planning_agent(&project).unwrap();
    assert!(
        matches!(
            planner,
            board_core::file_store::PlanningAgent::NoTool { .. }
        ),
        "no tool yet: {planner:?}"
    );

    write_stand_in(&bin, &out, &home);
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };
    // Our own agent is the board's binary started again.
    unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
    let server = Running::start(&home);

    let (code, _, err) = run_cli(
        &home,
        &cli_plan_args("No planner", "Add an export feature.", &[]),
    );
    assert_ne!(code, 0);
    assert!(err.contains("planning role"), "{err}");
    let no_plan = json_ok(
        &home,
        &[
            "--project",
            "No planner",
            "message",
            "ls",
            "--status",
            "all",
            "--json",
        ],
    );
    assert!(
        no_plan["messages"].as_array().unwrap().is_empty(),
        "{no_plan}"
    );

    // 1. No tool on the planning agent: refused with a reason, and nothing is saved.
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

    // 2. The CLI starts the plan with the planning agent and saves the request's image.
    let agent = store.list_agents(&project).unwrap().remove(0);
    store
        .update_agent(&project, &agent.id, None, None, Some("claude-code"), None)
        .unwrap();
    let image = root.path().join("screen.png");
    fs::write(&image, png()).unwrap();
    let started = json_ok(
        &home,
        &cli_plan_args(
            "Demo",
            "Add an export feature.\n\n![Screen](attachments/screen.png)",
            &["--image", image.to_str().unwrap()],
        ),
    );
    assert_eq!(started["planStarted"], true);
    assert_eq!(started["request"]["status"], "accepted");
    assert!(started["request"].get("agentId").is_none(), "{started}");
    let id = started["request"]["id"].as_str().unwrap().to_owned();
    let attachment = server.get(&format!(
        "/api/projects/{pid}/messages/{id}/attachments/screen.png"
    ));
    assert_eq!(attachment.status, 200, "{}", attachment.body);
    assert_eq!(attachment.bytes, png());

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
    let listed = wait_for_outcome(&server, &pid, &id);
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
    // The brief is the one prompt of the session, on its input and not in its arguments.
    assert!(!args.contains("# Plan the request"), "{args}");
    let first = fs::read_to_string(out.join("stdin.txt")).unwrap();
    let message: Value = serde_json::from_str(first.lines().next().unwrap()).unwrap();
    let brief = message["message"]["content"].as_str().unwrap();
    assert!(brief.contains("# Plan the request"), "{brief}");
    assert!(brief.contains("--project \"Demo\""), "{brief}");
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

    // 5. An explicit agent can run a plan even when the agent with the planning role has no tool.
    store
        .register_agent(
            &project,
            "Other planner",
            AgentRoles::BOTH,
            None,
            chrono::Utc::now(),
        )
        .unwrap();
    store
        .update_agent(
            &project,
            &agent.id,
            None,
            Some(AgentRoles::NONE),
            None,
            None,
        )
        .unwrap();
    assert!(matches!(
        store.planning_agent(&project).unwrap(),
        board_core::file_store::PlanningAgent::NoTool { .. }
    ));
    let started = json_ok(
        &home,
        &cli_plan_args(
            "Demo",
            "Update the export feature.",
            &["--agent", &agent.id],
        ),
    );
    assert_eq!(started["planStarted"], true);
    assert_eq!(started["request"]["status"], "accepted");
    let id = started["request"]["id"].as_str().unwrap().to_owned();
    assert_eq!(started["request"]["agentId"], agent.id.as_str());
    let shown = wait_for_end(&server, &pid, &id);
    assert_eq!(shown["plan"]["exitCode"], 0);
    assert_eq!(shown["request"]["agentId"], agent.id.as_str(), "{shown}");

    //    The card the plan made was created with the first agent with the execution role, and
    //    takes the chosen agent when the plan ends.
    let third = wait_for_outcome(&server, &pid, &id);
    assert_eq!(third["plan"]["state"], "done", "{third}");
    let card = third["plan"]["cards"][0].as_i64().unwrap();
    assert_eq!(
        store.task(&project, card).unwrap().agent_id.as_deref(),
        Some(agent.id.as_str())
    );

    // 6. A request saved with an agent and started later plans with that agent, even though the
    //    agent with the planning role has no tool.
    let saved = store
        .send_request(
            &project,
            SendRequestInput {
                text: "Plan it later.".into(),
                agent_id: Some(agent.id.clone()),
                ..SendRequestInput::default()
            },
            chrono::Utc::now(),
        )
        .unwrap();
    let later = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/{}/plan", saved.id),
        None,
    );
    assert_eq!(later.status, 202, "{}", later.body);
    wait_for_end(&server, &pid, &saved.id);

    // 7. A request for a card names no agent: it goes to the card's agent.
    let body = common::multipart(
        "b0und",
        &[
            ("text", "A note"),
            ("targetTaskId", "1"),
            ("agentId", "A-1"),
        ],
        &[],
    );
    let note = server.write_multipart(
        "POST",
        &format!("/api/projects/{pid}/messages/requests"),
        body,
        "b0und",
    );
    assert_eq!(note.status, 422, "{}", note.body);
    assert!(note.body.contains("agentId"), "{}", note.body);
    server.stop();
}

/// The request as the summary lists it, once the end of its plan is recorded.
fn wait_for_outcome(server: &Running, project: &str, id: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let summary = server
            .get(&format!("/api/projects/{project}/summary"))
            .json();
        let found = summary["messages"]
            .as_array()
            .and_then(|all| all.iter().find(|m| m["id"] == id).cloned());
        if let Some(message) = found.filter(|m| m["plan"]["state"] != "planning") {
            return message;
        }
        assert!(
            Instant::now() < deadline,
            "the outcome was not recorded: {summary}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}
