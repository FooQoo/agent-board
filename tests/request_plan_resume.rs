//! The planning run of a request has an owner like a card's run: its log can be read, a person
//! can steer it with a note, stop it, and resume it with the agent they choose, and the reason it
//! stopped is shown. The stand-in `claude` changes the process environment, so this binary holds
//! one test.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::{AgentRoles, FileStore};
use common::{Running, demo_project, json_ok};
use rusqlite::Connection;
use serde_json::Value;

/// A planning session that reports a session id, makes no card, and ends well.
fn write_stand_in(bin: &Path, out: &Path) {
    let script = bin.join("claude");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             IFS= read -r first\n\
             printf '%s\\n' \"$first\" >> \"{out}/stdin.txt\"\n\
             printf 'START %s\\n' \"$*\" >> \"{out}/args.txt\"\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"plan-session\"}}'\n\
             echo '{{\"type\":\"result\",\"subtype\":\"success\",\"session_id\":\"plan-session\",\"result\":\"ok\",\"permission_denials\":[]}}'\n\
             cat > /dev/null\n",
            out = out.display(),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The first message of the nth start, which the stand-in recorded as one line of JSON.
fn first_message(out: &Path, n: usize) -> String {
    let text = fs::read_to_string(out.join("stdin.txt")).unwrap_or_default();
    let line = text.lines().nth(n).unwrap_or_default();
    let message: Value = serde_json::from_str(line).unwrap_or(Value::Null);
    message["message"]["content"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn starts(out: &Path) -> usize {
    fs::read_to_string(out.join("args.txt"))
        .unwrap_or_default()
        .matches("START ")
        .count()
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn the_planning_run_of_a_request_can_be_read_steered_stopped_and_resumed() {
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
    let first = store.list_agents(&project).unwrap().remove(0);
    store
        .update_agent(&project, &first.id, None, None, Some("claude-code"), None)
        .unwrap();
    let other = store
        .register_agent(
            &project,
            "Other planner",
            AgentRoles::BOTH,
            Some("claude-code"),
            chrono::Utc::now(),
        )
        .unwrap()
        .id;
    write_stand_in(&bin, &out);
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };
    // Our own agent is the binary started again.
    unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
    let server = Running::start(&home);

    let started = json_ok(
        &home,
        &[
            "--project",
            "Demo",
            "message",
            "send",
            "--actor",
            "human",
            "--text",
            "Add an export feature.",
            "--plan",
            "--json",
        ],
    );
    let id = started["request"]["id"].as_str().unwrap().to_owned();
    let run_url = format!("/api/projects/{pid}/messages/{id}/run");
    wait_for("the plan to end", || {
        let reply = server.get(&run_url).json();
        reply["state"] == "ended" && starts(&out) == 1
    });

    // The run is the request's: its state, the saved session, and the agent that ran it.
    // The session runs without the board's hooks: its first message carries the progress table
    // once, after the brief.
    let brief = first_message(&out, 0);
    assert!(brief.starts_with("# Plan the request"), "{brief}");
    assert_eq!(brief.matches("AGBOARD_PROGRESS").count(), 1, "{brief}");
    assert!(
        brief.find("## What to do") < brief.find("AGBOARD_PROGRESS"),
        "{brief}"
    );
    let run = server.get(&run_url).json();
    assert_eq!(run["savedSession"], true, "{run}");
    assert_eq!(run["agentId"], first.id.as_str(), "{run}");
    assert_eq!(
        run["reason"],
        Value::Null,
        "a plan that ended well has no reason: {run}"
    );

    // Its log opens from the request, and reads to the end of the run.
    let log = server.get(&format!("{run_url}/log"));
    assert_eq!(log.status, 200, "{}", log.body);
    assert!(log.body.contains("event: snapshot"), "{}", log.body);
    assert!(log.body.contains("event: end"), "{}", log.body);

    // A note resumes the stopped session with it.
    let noted = server.write(
        "POST",
        &run_url,
        Some(r#"{"note":"Use two cards at most."}"#),
    );
    assert_eq!(noted.status, 202, "{}", noted.body);
    wait_for("the resumed plan to start", || starts(&out) == 2);
    let args = fs::read_to_string(out.join("args.txt")).unwrap();
    let second = args.split("START ").nth(2).unwrap();
    assert!(second.contains("--resume"), "{second}");
    let brief = first_message(&out, 1);
    assert!(brief.contains("A note from the person"), "{brief}");
    assert!(brief.contains("Use two cards at most."), "{brief}");
    assert!(
        !brief.contains("AGBOARD_PROGRESS"),
        "a resumed session read the table already: {brief}"
    );
    wait_for("the resumed plan to end", || {
        server.get(&run_url).json()["state"] == "ended"
    });
    let log = server.get(&format!("{run_url}/log"));
    assert!(log.body.contains("run_boundary"), "{}", log.body);
    // The note that resumed the plan shows in its log, as one handed to the resumed session.
    let notes = server.logged_notes(&format!("{run_url}/log"));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["text"], "Use two cards at most.");
    assert_eq!(notes[0]["noteWay"], "resume");

    // The plan waits for the end of a usage limit: the reason shows, and another agent can take
    // the plan over from the same bar.
    let conn = Connection::open(home.join("agboard.db")).unwrap();
    conn.busy_timeout(Duration::from_secs(10)).unwrap();
    let latest = "(SELECT MAX(work_id) FROM board_runs WHERE request_id = ?1)";
    conn.execute(
        &format!("UPDATE work_items SET lane = 'backlog', phase = 'requested' WHERE id = {latest}"),
        [&id],
    )
    .unwrap();
    conn.execute(
        &format!(
            "UPDATE scheduler_work SET waiting_reason = 'rate_limited', retry_at = 4000000000
             WHERE work_id = {latest}"
        ),
        [&id],
    )
    .unwrap();
    let waiting = server.get(&run_url).json();
    assert_eq!(waiting["state"], "queued", "{waiting}");
    assert_eq!(waiting["reason"], "rate_limited", "{waiting}");
    let refused = server.write("POST", &run_url, Some("{}"));
    assert_eq!(refused.status, 409, "{}", refused.body);
    let body = format!(r#"{{"agentId":"{other}"}}"#);
    let chosen = server.write("POST", &run_url, Some(&body));
    assert_eq!(chosen.status, 202, "{}", chosen.body);
    wait_for("the other agent to start", || starts(&out) == 3);
    let args = fs::read_to_string(out.join("args.txt")).unwrap();
    let third = args.split("START ").nth(3).unwrap();
    assert!(!third.contains("--resume"), "a new session: {third}");
    let brief = first_message(&out, 2);
    assert!(
        brief.contains("A new session continues the planning of request"),
        "{brief}"
    );
    assert_eq!(brief.matches("AGBOARD_PROGRESS").count(), 1, "{brief}");
    wait_for("the third run to end", || {
        server.get(&run_url).json()["state"] == "ended"
    });
    assert_eq!(
        server.get(&run_url).json()["agentId"],
        other.as_str(),
        "the other agent ran it"
    );

    // Stopping a run that is not going changes nothing; a refusal names its reason.
    let stopped = server.write("POST", &format!("{run_url}/stop"), Some("{}"));
    assert_eq!(stopped.status, 200, "{}", stopped.body);
    assert_eq!(stopped.json()["stopped"], false);
    let unknown = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/Q-99/run"),
        Some("{}"),
    );
    assert_eq!(unknown.status, 404, "{}", unknown.body);
}
