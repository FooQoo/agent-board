//! The saved session of a plan is gone on the provider's side. The answer that resumes the plan
//! fails to reopen it once, and the retry opens a new session that starts with what the earlier
//! run did and the answer; the plan then ends, with no further resume of the lost session. The
//! stand-in `claude` changes the process environment, so this binary holds one test.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use common::{Running, demo_project, json_ok};
use serde_json::json;

/// The stand-in planning session. The n-th start records its arguments as `args-<n>.txt` and
/// its first message as `stdin-<n>.txt`. The first start asks one decision without waiting.
/// A resume fails without reporting a session while `broken` exists; otherwise every start
/// reports its session and ends well.
fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let question = r#"{"questions":[{"body":"Export CSV or JSON?","choices":[{"id":"csv","label":"CSV"},{"id":"json","label":"JSON"}]}]}"#;
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
IFS= read -r first
# Written aside and moved into place, so a reader never sees a half-written message.
printf '%s' "$first" > "$OUT/.stdin-$n.tmp"
mv "$OUT/.stdin-$n.tmp" "$OUT/stdin-$n.txt"
id="session-$n"
while [ $# -gt 0 ]; do
  case "$1" in
    --resume) id="$2"; resumed=1 ;;
    --session-id) id="$2" ;;
  esac
  shift
done
if [ -n "$resumed" ] && [ -f "$OUT/broken" ]; then
  echo "No conversation found with session ID: $id" >&2
  exit 1
fi
echo '{{"type":"system","subtype":"init","session_id":"'"$id"'"}}'
if [ "$n" = 1 ]; then
  AGBOARD_HOME="{home}" "{agboard}" --project Demo message ask --actor ai --no-wait --kind decision \
    --questions-json '{question}' > "$OUT/ask.txt" 2>&1
  echo '{{"type":"assistant","session_id":"'"$id"'","message":{{"role":"assistant","content":[{{"type":"text","text":"The plan is awaiting the export format."}}]}}}}'
fi
echo '{{"type":"result","subtype":"success","session_id":"'"$id"'","result":"ok","permission_denials":[]}}'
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
fn a_plan_whose_session_is_gone_continues_in_a_new_session_once() {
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
    wait_for("the plan to wait for its answer", || {
        plan_state() == "awaiting"
    });
    let detail = server.get(&detail_url).json();
    let asked = detail["plan"]["questions"][0]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{detail} / {}", read(&out, "ask.txt")))
        .to_owned();

    // The saved session is gone: the answer's resume fails once, and the retry is a new
    // session that starts with the earlier run's work and the answer.
    fs::write(out.join("broken"), "").unwrap();
    let body = json!({"answers": [{"questionId": asked, "choiceId": "json"}]}).to_string();
    let answered = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/answers"),
        Some(&body),
    );
    assert_eq!(answered.status, 200, "{}", answered.body);
    // `args-3.txt` is written before the stand-in reads its message, so wait for the message too.
    wait_for("the new session", || {
        starts(&out) == 3 && out.join("stdin-3.txt").exists()
    });
    assert!(
        read(&out, "args-2.txt").contains("--resume"),
        "the answer resumes first"
    );
    let retry = read(&out, "args-3.txt");
    assert!(
        !retry.contains("--resume"),
        "the retry opens a new session: {retry}"
    );
    let message = read(&out, "stdin-3.txt");
    assert!(
        message.contains("## What the earlier runs did"),
        "{message}"
    );
    assert!(
        message.contains("The plan is awaiting the export format."),
        "{message}"
    );
    assert!(
        message.contains("The answers to your questions"),
        "{message}"
    );
    assert!(message.contains(&asked), "{message}");

    // The plan ends from the new session, and the lost session is not resumed again.
    wait_for("the plan to end", || {
        server.get(&format!("{detail_url}/run")).json()["state"] == "ended"
    });
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(starts(&out), 3, "one failed resume, then one new session");
}
