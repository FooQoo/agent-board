//! A person answers the questions of a plan one after another. The first answer resumes the
//! plan, and an answer that arrives while the resumed plan runs is typed into its session: the
//! plan is not stopped and resumed again for it, so it is not cut off once per answer. The
//! stand-in `claude` changes the process environment, so this binary holds one test.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use common::{Running, demo_project, json_ok};
use rusqlite::Connection;
use serde_json::{Value, json};

/// The stand-in planning session. The n-th start records its arguments as `args-<n>.txt` and
/// its first message as `stdin-<n>.txt`. The first start asks two decisions without waiting and
/// ends well. A later start reports its session, marks `turn-<n>`, and keeps its turn running
/// until a second message comes in, which it records as `note-<n>.txt`, then ends well.
fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let questions = r#"{"questions":[{"body":"Which screen?","choices":[{"id":"card","label":"Card"},{"id":"board","label":"Board"}]},{"body":"Which width?","choices":[{"id":"narrow","label":"Narrow"},{"id":"wide","label":"Wide"}]}]}"#;
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-$n.txt"
echo '{{"type":"system","subtype":"init","session_id":"plan-session"}}'
if [ "$n" = 1 ]; then
  AGBOARD_HOME="{home}" "{agboard}" --project Demo message ask --actor ai --no-wait --kind decision \
    --questions-json '{questions}' > "$OUT/ask.txt" 2>&1
else
  touch "$OUT/turn-$n"
  IFS= read -r second
  printf '%s' "$second" > "$OUT/note-$n.txt"
fi
echo '{{"type":"result","subtype":"success","session_id":"plan-session","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
        home = home.display(),
        agboard = env!("CARGO_BIN_EXE_agboard"),
    );
    let path = bin.join("claude");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn starts(out: &Path) -> usize {
    fs::read_dir(out)
        .map(|dir| {
            dir.filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().starts_with("args-"))
                .count()
        })
        .unwrap_or(0)
}

fn read(out: &Path, name: &str) -> String {
    fs::read_to_string(out.join(name)).unwrap_or_default()
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn an_answer_to_a_running_plan_goes_into_its_session_without_stopping_it() {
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
            "Tidy up the header.",
            "--plan",
            "--json",
        ],
    );
    let id = started["request"]["id"].as_str().unwrap().to_owned();
    let detail_url = format!("/api/projects/{pid}/messages/{id}");
    let run_url = format!("{detail_url}/run");
    let plan_state = || server.get(&detail_url).json()["request"]["plan"]["state"].clone();

    // The first session asks two questions and ends: the plan waits for the answers.
    wait_for("the plan to wait for its answers", || {
        plan_state() == "awaiting"
    });
    let detail = server.get(&detail_url).json();
    let asked: Vec<String> = detail["plan"]["questions"]
        .as_array()
        .unwrap_or_else(|| panic!("{detail} / {}", read(&out, "ask.txt")))
        .iter()
        .map(|q| q["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(asked.len(), 2, "{detail}");
    let answer = |question: &str, choice: &str| {
        let body = json!({"answers": [{"questionId": question, "choiceId": choice}]}).to_string();
        let reply = server.write(
            "POST",
            &format!("/api/projects/{pid}/messages/answers"),
            Some(&body),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    };

    // The first answer resumes the saved session, whose turn keeps running.
    answer(&asked[0], "card");
    wait_for("the resumed plan to run its turn", || {
        out.join("turn-2").exists()
    });
    assert!(read(&out, "args-2.txt").contains("--resume"));
    assert!(read(&out, "stdin-2.txt").contains(&asked[0]));

    // The second answer comes while that turn runs: it goes into the running session.
    answer(&asked[1], "wide");
    wait_for("the second answer to reach the running session", || {
        out.join("note-2.txt").exists()
    });
    let note = read(&out, "note-2.txt");
    assert!(note.contains(&asked[1]), "{note}");
    assert!(note.contains("Choice: Wide (`wide`)"), "{note}");
    wait_for("the second answer to be accepted", || {
        !server
            .get(&format!("/api/projects/{pid}/messages/{}", asked[1]))
            .json()["question"]["reply"]["acceptedAt"]
            .is_null()
    });
    wait_for("the resumed plan to end", || {
        server.get(&run_url).json()["state"] == "ended"
    });

    // The plan was never stopped for an answer, and no other session was started.
    assert_eq!(starts(&out), 2, "one resume for both answers");
    let conn = Connection::open(home.join("agboard.db")).unwrap();
    conn.busy_timeout(Duration::from_secs(10)).unwrap();
    let stopped: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM board_runs WHERE request_id = ?1 AND stopped_at IS NOT NULL",
            [&id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stopped, 0, "no run of the plan was stopped");
    let failed: Vec<Value> = {
        let mut statement = conn
            .prepare(
                "SELECT exit_code FROM board_runs WHERE request_id = ?1 AND exit_code IS NOT 0",
            )
            .unwrap();
        statement
            .query_map([&id], |row| row.get::<_, Option<i64>>(0))
            .unwrap()
            .map(|code| json!(code.unwrap()))
            .collect()
    };
    assert!(failed.is_empty(), "every run ended well: {failed:?}");
}
