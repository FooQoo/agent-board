//! A start of the planning run that failed halfway does not hold the plan back. When the board
//! tried to continue a plan with its answers, it created the new run and linked it to the
//! request, and then failed before it gave the run to the scheduler (the board was busy when the
//! request was marked as planning again). That run read as waiting to start, and no later answer
//! ever continued the plan. Now the next answer continues the plan in its place. The stand-in
//! `claude` changes the process environment, so this binary holds one test.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::system::store::{NewWork, RuntimeStore, WorkKind};
use common::{Running, demo_project, json_ok};
use serde_json::json;

/// A planning session that, the first time, asks two decisions without waiting and ends well
/// without a card; every later time it only ends well.
fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let script = bin.join("claude");
    let questions = r#"{"questions":[{"body":"Which operations?","choices":[{"id":"move_only","label":"Move"},{"id":"move_and_create","label":"Move and create"}]},{"body":"Keep a set version?","choices":[{"id":"preserve","label":"Keep"},{"id":"overwrite","label":"Overwrite"}]}]}"#;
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
                 --questions-json '{questions}' >> \"{out}/ask.txt\" 2>&1\n\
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
fn answers_continue_a_plan_whose_earlier_continuation_failed_to_start() {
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
            "Give a card the current version when it moves to Todo.",
            "--plan",
            "--json",
        ],
    );
    let id = started["request"]["id"].as_str().unwrap().to_owned();
    let detail_url = format!("/api/projects/{pid}/messages/{id}");
    let plan_state = || server.get(&detail_url).json()["request"]["plan"]["state"].clone();

    // The session asked two questions and ended with no card: the plan waits for the answers.
    wait_for("the plan to wait for its answers", || {
        plan_state() == "awaiting"
    });
    let detail = server.get(&detail_url).json();
    let asked: Vec<String> = detail["plan"]["questions"]
        .as_array()
        .unwrap_or_else(|| panic!("{detail} / {:?}", fs::read_to_string(out.join("ask.txt"))))
        .iter()
        .map(|q| q["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(asked.len(), 2, "{detail}");
    assert_eq!(starts(&out), 1);

    // A continuation that failed halfway: its run was created and linked to the request, and
    // never given to the scheduler, so it reads as waiting to start.
    let runtime = RuntimeStore::open(&home.join("agboard.db")).unwrap();
    let workspace = home.join("shared");
    let orphan = runtime
        .create_work(NewWork {
            project_id: &pid,
            workspace: &workspace,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: &format!("Plan request {id}"),
            rank: 0,
        })
        .unwrap()
        .id;
    runtime
        .link_request_rerun(orphan, &pid, &id, "Continue the plan.")
        .unwrap();
    let owner = board_core::system::runs::RunOwner::Request(id.clone());
    assert_eq!(
        runtime.board_run_state_of(&pid, &owner).unwrap().state,
        "queued"
    );

    // Both questions are answered from the board.
    let body = json!({"answers": [
        {"questionId": asked[0], "choiceId": "move_and_create"},
        {"questionId": asked[1], "choiceId": "preserve"},
    ]})
    .to_string();
    let answered = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/answers"),
        Some(&body),
    );
    assert_eq!(answered.status, 200, "{}", answered.body);

    // The answers continue the plan all the same: the run that never started gives way, and the
    // saved session resumes with both answers.
    wait_for("the plan to resume", || starts(&out) == 2);
    let args = fs::read_to_string(out.join("args.txt")).unwrap();
    let second = args.split("START ").nth(2).unwrap();
    assert!(second.contains("--resume"), "{second}");
    for question in &asked {
        wait_for("the answers to be accepted", || {
            let shown = server
                .get(&format!("/api/projects/{pid}/messages/{question}"))
                .json();
            !shown["question"]["reply"]["acceptedAt"].is_null()
        });
    }
    let orphan_run = runtime.board_run_state_of(&pid, &owner).unwrap();
    assert_ne!(orphan_run.work_id, Some(orphan.0), "{orphan_run:?}");
    assert_eq!(starts(&out), 2, "the answers resume the plan once");
}
