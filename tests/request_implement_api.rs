//! A request without a target card that asks to go on to implementation: its planning session
//! (a stand-in `claude` script on `PATH`) makes one small card in Todo and the board starts it
//! the way "Run now" does; a plan of several cards stops in the Backlog with the reason in the
//! request's detail. The stand-in changes the process environment, so this test has its own
//! binary.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use common::{Running, demo_project};
use serde_json::Value;

fn send(server: &Running, project: &str, text: &str, implement: Option<&str>) -> common::Reply {
    let mut parts = vec![("text", text), ("plan", "true")];
    if let Some(value) = implement {
        parts.push(("implement", value));
    }
    let body = common::multipart("b0und", &parts, &[]);
    server.write_multipart(
        "POST",
        &format!("/api/projects/{project}/messages/requests"),
        body,
        "b0und",
    )
}

fn wait_until(server: &Running, project: &str, id: &str, done: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        let json = server
            .get(&format!("/api/projects/{project}/messages/{id}"))
            .json();
        if done(&json) {
            return json;
        }
        assert!(Instant::now() < deadline, "no change in time: {json}");
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// The stand-in: a planning session (plan mode) adds what `mode` says; any other session is
/// the implementation run and records that it started.
fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let script = bin.join("claude");
    // A card made straight in Todo needs at least one acceptance condition.
    fs::write(
        out.join("desc.md"),
        "---\nacceptance:\n  - id: AC-1\n    text: The file exists.\n    done: false\n---\n",
    )
    .unwrap();
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             IFS= read -r first\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s1\"}}'\n\
             case \"$*\" in\n\
             *'permission-mode plan'*)\n\
               export AGBOARD_HOME=\"{home}\" AGBOARD_AUTOSTART=0 AGBOARD_WATCH=poll\n\
               A=\"{agboard} --project Demo\"\n\
               printf 'PLAN %s %s\\n' \"$*\" \"$first\" >> \"{out}/plan.txt\"\n\
               if [ \"$(cat {out}/mode)\" = one ]; then\n\
                 $A add 'Write hello' --assignee ai --actor ai --desc-file \"{out}/desc.md\" >> \"{out}/cmd.txt\" 2>&1\n\
               else\n\
                 $A epic add BIG --name 'Big' --actor ai >> \"{out}/cmd.txt\" 2>&1\n\
                 $A add First --assignee ai --actor ai --backlog --epic BIG >> \"{out}/cmd.txt\" 2>&1\n\
                 $A add Second --assignee ai --actor ai --backlog --epic BIG >> \"{out}/cmd.txt\" 2>&1\n\
               fi;;\n\
             *) printf 'RUN %s\\n' \"$*\" >> \"{out}/run.txt\";;\n\
             esac\n\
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
fn a_small_request_goes_on_to_implementation_and_a_big_one_stops_in_the_backlog() {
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

    // `implement` needs `plan`: it is refused alone, and nothing is saved.
    let body = common::multipart("b0und", &[("text", "x"), ("implement", "true")], &[]);
    let refused = server.write_multipart(
        "POST",
        &format!("/api/projects/{pid}/messages/requests"),
        body,
        "b0und",
    );
    assert_eq!(refused.status, 422, "{}", refused.body);

    // 1. One small card: made in Todo by the planning session, then started by the board, which moves it to Doing.
    fs::write(out.join("mode"), "one").unwrap();
    let started = send(&server, &pid, "Add a file named hello.txt.", Some("true"));
    assert_eq!(started.status, 201, "{}", started.body);
    let id = started.json()["request"]["id"].as_str().unwrap().to_owned();
    let shown = wait_until(&server, &pid, &id, |json| {
        json["plan"]["implementation"]["state"] == "ended"
    });
    assert_eq!(shown["plan"]["implement"], true);
    assert_eq!(shown["plan"]["followUp"], Value::Null);
    let tasks = shown["plan"]["created"]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1, "{shown}");
    assert_eq!(tasks[0]["taskStatus"], "doing", "{shown}");
    assert_eq!(shown["plan"]["implementation"]["taskId"], tasks[0]["id"]);
    assert_eq!(shown["plan"]["implementation"]["exitCode"], 0);
    let run = fs::read_to_string(out.join("run.txt")).unwrap();
    assert_eq!(run.matches("RUN ").count(), 1, "{run}");
    let plan_args = fs::read_to_string(out.join("plan.txt")).unwrap();
    assert!(plan_args.contains("Do not pass `--backlog`"), "{plan_args}");

    // 2. Several cards: the plan stays in the Backlog, and the detail says why.
    fs::write(out.join("mode"), "many").unwrap();
    let big = send(
        &server,
        &pid,
        "Build the whole export feature.",
        Some("true"),
    );
    assert_eq!(big.status, 201, "{}", big.body);
    let big_id = big.json()["request"]["id"].as_str().unwrap().to_owned();
    let shown = wait_until(&server, &pid, &big_id, |json| {
        json["plan"]["followUp"].is_string()
    });
    assert_eq!(
        shown["plan"]["followUp"],
        "The plan has several cards; sent to Backlog."
    );
    assert_eq!(shown["plan"]["implementation"], Value::Null);
    assert_eq!(
        shown["plan"]["created"]["tasks"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        fs::read_to_string(out.join("run.txt"))
            .unwrap()
            .matches("RUN ")
            .count(),
        1,
        "no second run"
    );

    // 3. Without `implement` a planning run starts nothing, even for one Todo card.
    fs::write(out.join("mode"), "one").unwrap();
    let plain = send(&server, &pid, "Another small thing.", None);
    assert_eq!(plain.status, 201, "{}", plain.body);
    let plain_id = plain.json()["request"]["id"].as_str().unwrap().to_owned();
    let shown = wait_until(&server, &pid, &plain_id, |json| {
        json["plan"]["state"] == "ended"
    });
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(shown["plan"]["implement"], false);
    assert_eq!(
        fs::read_to_string(out.join("run.txt"))
            .unwrap()
            .matches("RUN ")
            .count(),
        1,
        "still one run"
    );
    server.stop();
}
