//! A planning session that asks a question and ends waits for the answer, and the answer resumes
//! that session with the answer as its first message. The stand-in `claude` changes the process
//! environment, so this binary holds one test.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use common::{Running, demo_project, json_ok};
use serde_json::{Value, json};

/// A planning session that, the first time, asks one decision without waiting and ends well
/// without a card; every later time it only ends well.
fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let script = bin.join("claude");
    let question = r#"{"questions":[{"body":"Export CSV or JSON?","choices":[{"id":"csv","label":"CSV"},{"id":"json","label":"JSON"}]}]}"#;
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             IFS= read -r first\n\
             printf '%s\\n' \"$first\" >> \"{out}/stdin.txt\"\n\
             printf 'START %s\\n' \"$*\" >> \"{out}/args.txt\"\n\
             if [ ! -f \"{out}/asked\" ]; then\n\
               touch \"{out}/asked\"\n\
               AGBOARD_HOME=\"{home}\" \"{agboard}\" --project Demo message ask --actor ai --no-wait --kind decision \
                 --questions-json '{question}' >> \"{out}/ask.txt\" 2>&1\n\
             fi\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"plan-session\"}}'\n\
             echo '{{\"type\":\"result\",\"subtype\":\"success\",\"session_id\":\"plan-session\",\"result\":\"ok\",\"permission_denials\":[]}}'\n\
             cat > /dev/null\n",
            out = out.display(),
            agboard = env!("CARGO_BIN_EXE_agboard"),
            home = home.display(),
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
fn an_answer_resumes_the_planning_session_that_asked() {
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
    write_stand_in(&bin, &out, &home);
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
    let detail_url = format!("/api/projects/{pid}/messages/{id}");
    let plan_state = || server.get(&detail_url).json()["request"]["plan"]["state"].clone();

    // The session asked and ended with no card: the plan waits for the answer.
    let deadline = Instant::now() + Duration::from_secs(60);
    while plan_state() != "awaiting" {
        assert!(
            Instant::now() < deadline,
            "the plan did not wait for its answer: {} / ask: {:?}",
            server.get(&detail_url).json(),
            fs::read_to_string(out.join("ask.txt"))
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let detail = server.get(&detail_url).json();
    let asked = detail["plan"]["questions"][0]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{detail} / {:?}", fs::read_to_string(out.join("ask.txt"))))
        .to_owned();
    assert_eq!(detail["plan"]["questions"][0]["status"], "open", "{detail}");
    let question = server
        .get(&format!("/api/projects/{pid}/messages/{asked}"))
        .json();
    assert_eq!(question["question"]["requestId"], id.as_str(), "{question}");
    assert_eq!(starts(&out), 1);

    // The agent that planned loses its tool: the answer cannot resume the plan, which keeps
    // waiting, and the reason shows with the request's run.
    let agents_file = home.join("shared/projects").join(&pid).join("agents.json");
    let original = task_record::read_to_string(&agents_file).unwrap();
    let mut agents: Value = serde_json::from_str(&original).unwrap();
    for agent in agents["agents"].as_array_mut().unwrap() {
        agent["tool"] = Value::Null;
    }
    task_record::write(&agents_file, serde_json::to_string_pretty(&agents).unwrap()).unwrap();
    let body = json!({"answers": [{"questionId": asked, "choiceId": "json"}]}).to_string();
    let answered = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/answers"),
        Some(&body),
    );
    assert_eq!(answered.status, 200, "{}", answered.body);
    let run_url = format!("/api/projects/{pid}/messages/{id}/run");
    wait_for("the reason the plan cannot resume", || {
        server.get(&run_url).json()["answersBlocked"].is_string()
    });
    let run = server.get(&run_url).json();
    assert!(
        run["answersBlocked"].as_str().unwrap().contains("no tool"),
        "{run}"
    );
    assert_eq!(plan_state(), "awaiting");
    assert_eq!(starts(&out), 1);

    // Once the agent has its tool again, the answer resumes the saved session as the first
    // message, at the next try.
    task_record::write(&agents_file, &original).unwrap();
    wait_for("the plan to resume", || starts(&out) == 2);
    assert!(server.get(&run_url).json().get("answersBlocked").is_none());
    let args = fs::read_to_string(out.join("args.txt")).unwrap();
    let second = args.split("START ").nth(2).unwrap();
    assert!(second.contains("--resume"), "{second}");
    let brief = first_message(&out, 1);
    assert!(brief.contains("The answers to your questions"), "{brief}");
    assert!(
        brief.contains("Check what is on the board already"),
        "{brief}"
    );
    assert!(
        brief.find("Check what is on the board already")
            < brief.find("The answers to your questions"),
        "{brief}"
    );
    assert!(brief.contains(&asked), "{brief}");
    assert!(brief.contains("Choice: JSON (`json`)"), "{brief}");

    // The answer reached the session, so it is accepted; the resumed plan ends with nothing
    // left open and no card, so it fails as before.
    wait_for("the answer to be accepted", || {
        let shown = server
            .get(&format!("/api/projects/{pid}/messages/{asked}"))
            .json();
        !shown["question"]["reply"]["acceptedAt"].is_null()
    });
    wait_for("the resumed plan to end", || plan_state() == "failed");
    assert_eq!(starts(&out), 2, "one answer resumes the plan once");
}

#[path = "support/task_record.rs"]
mod task_record;
