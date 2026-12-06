//! A person takes a request off the Messages lists whatever became of it: an open request is
//! withdrawn, a plan that waits is canceled and never starts, a plan that runs is stopped and the
//! card it made stays, and one that is over is only set aside. A repeat has no second effect. The
//! planning sessions are a stand-in `claude` on `PATH`, so this test lives in its own binary.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::decisions::record::QuestionKind;
use board_core::business::decisions::{AskInput, AskQuestion, SendRequestInput};
use board_core::business::store::FileStore;
use board_core::business::store::model::Choice;
use board_core::domain::Actor;
use common::{Running, demo_project};
use serde_json::Value;

/// Each launch takes the next number N and records `startedN`. The first adds a card to the
/// Backlog, then works until its input closes (the stop); any later launch ends at once.
fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let script = bin.join("claude");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             OUT=\"{out}\"\n\
             N=1\n\
             while ! mkdir \"$OUT/launch$N\" 2>/dev/null; do N=$((N+1)); done\n\
             IFS= read -r first\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"plan-'$N'\"}}'\n\
             export AGBOARD_HOME=\"{home}\" AGBOARD_AUTOSTART=0 AGBOARD_WATCH=poll\n\
             if [ \"$N\" = 1 ]; then\n\
             {agboard} --project Demo add Planned --assignee ai --actor ai --backlog >> \"$OUT/cmd.txt\" 2>&1\n\
             touch \"$OUT/started$N\"\n\
             while IFS= read -r line; do :; done\n\
             else\n\
             touch \"$OUT/started$N\"\n\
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

fn send_plan(server: &Running, project: &str, text: &str) -> String {
    let body = common::multipart("b0und", &[("text", text), ("plan", "true")], &[]);
    let reply = server.write_multipart(
        "POST",
        &format!("/api/projects/{project}/messages/requests"),
        body,
        "b0und",
    );
    assert_eq!(reply.status, 201, "{}", reply.body);
    reply.json()["request"]["id"].as_str().unwrap().to_owned()
}

fn set_aside(server: &Running, project: &str, id: &str) -> common::Reply {
    server.write(
        "POST",
        &format!("/api/projects/{project}/messages/{id}/set-aside"),
        None,
    )
}

fn detail(server: &Running, project: &str, id: &str) -> Value {
    server
        .get(&format!("/api/projects/{project}/messages/{id}"))
        .json()
}

fn run_state(server: &Running, project: &str, id: &str) -> String {
    server
        .get(&format!("/api/projects/{project}/messages/{id}/run"))
        .json()["state"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_request_is_set_aside_in_every_state_and_what_goes_on_ends_first() {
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
    let agent = store.list_agents(&project).unwrap().remove(0);
    store
        .update_agent(&project, &agent.id, None, None, Some("claude-code"), None)
        .unwrap();
    write_stand_in(&bin, &out, &home);
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };
    // Our own agent is the board's binary started again.
    unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
    let server = Running::start(&home);
    // One planning session at a time, so a second plan waits for the first.
    let limit = server.write(
        "PATCH",
        &format!("/api/projects/{pid}/agents/{}", agent.id),
        Some(r#"{"maxSessions":1}"#),
    );
    assert_eq!(limit.status, 200, "{}", limit.body);

    // 1. An open request no agent picked up is withdrawn, then set aside.
    let open = store
        .send_request(
            &project,
            SendRequestInput {
                text: "Nobody picked this up.".into(),
                ..SendRequestInput::default()
            },
            chrono::Utc::now(),
        )
        .unwrap()
        .id;
    let reply = set_aside(&server, &pid, &open);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body["withdrawn"], true, "{body}");
    assert_eq!(body["stopped"], false, "{body}");
    assert_eq!(
        detail(&server, &pid, &open)["request"]["status"],
        "withdrawn"
    );

    // 2. A plan that runs, and a second one queued behind it on the same agent.
    let running = send_plan(&server, &pid, "Plan the export.");
    wait_for("the first planning session", || {
        out.join("started1").exists()
    });
    let queued = send_plan(&server, &pid, "Plan the import.");
    assert_eq!(run_state(&server, &pid, &queued), "queued");

    //    The queued plan is canceled and set aside; it never starts.
    let reply = set_aside(&server, &pid, &queued);
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.json()["stopped"], true, "{}", reply.body);
    assert_ne!(run_state(&server, &pid, &queued), "queued");

    //    The running plan is stopped and set aside; the card it made stays on the board.
    let reply = set_aside(&server, &pid, &running);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body["stopped"], true, "{body}");
    assert_eq!(body["withdrawn"], false, "{body}");
    wait_for("the stopped plan's outcome", || {
        detail(&server, &pid, &running)["request"]["plan"]["state"] == "failed"
    });
    let shown = detail(&server, &pid, &running);
    assert_eq!(shown["request"]["plan"]["failure"], "stopped", "{shown}");
    let made = shown["request"]["plan"]["cards"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(made.len(), 1, "{shown}");
    let card = made[0].as_i64().unwrap();
    assert!(store.task(&project, card).is_ok(), "the card stays");
    // The queued plan never started, even after the slot freed.
    std::thread::sleep(Duration::from_secs(3));
    assert!(!out.join("started2").exists(), "the canceled plan started");

    // 3. A repeat has no second effect, and a plan that is over is only set aside.
    for id in [&open, &queued, &running] {
        let reply = set_aside(&server, &pid, id);
        assert_eq!(reply.status, 200, "{}", reply.body);
        let body = reply.json();
        assert_eq!(
            (&body["withdrawn"], &body["stopped"]),
            (&Value::Bool(false), &Value::Bool(false)),
            "{body}"
        );
    }
    let ids = store.set_aside_ids(&project).unwrap();
    assert_eq!(ids, vec![open.clone(), queued.clone(), running.clone()]);

    // 4. None of them comes back in the pages of finished requests.
    let page = server
        .get(&format!(
            "/api/projects/{pid}/messages/settled?type=request&limit=50"
        ))
        .json();
    let listed: Vec<&str> = page["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    for id in [&open, &queued, &running] {
        assert!(!listed.contains(&id.as_str()), "{page}");
        assert!(
            page["setAside"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == id.as_str()),
            "{page}"
        );
    }

    // 5. An open question still needs its answer first.
    let question = store
        .ask_questions(
            &project,
            AskInput {
                held: false,
                urgent: None,
                kind: QuestionKind::Decision,
                actor: Actor::Ai,
                questions: vec![AskQuestion {
                    body: "Which one?".into(),
                    choices: vec![
                        Choice {
                            id: "a".into(),
                            label: "A".into(),
                        },
                        Choice {
                            id: "b".into(),
                            label: "B".into(),
                        },
                    ],
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: Vec::new(),
                }],
                tasks: vec![1],
            },
            chrono::Utc::now(),
        )
        .unwrap()
        .remove(0)
        .id;
    let refused = set_aside(&server, &pid, &question);
    assert_eq!(refused.status, 409, "{}", refused.body);
    assert_eq!(refused.code(), "message_still_open");
    server.stop();
}
