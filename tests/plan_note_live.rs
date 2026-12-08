//! A note a person sends to a plan whose session is running is typed into that session, and the
//! plan's run log shows it where it arrived. The stand-in `claude` changes the process
//! environment, so this binary holds one test.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use common::{Running, demo_project, json_ok};

/// The stand-in planning session: it reports its session, marks `turn`, keeps its turn running
/// until a second message comes in, which it records as `note.txt`, then ends well.
fn write_stand_in(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
IFS= read -r first
echo '{{"type":"system","subtype":"init","session_id":"plan-session"}}'
touch "$OUT/turn"
IFS= read -r second
printf '%s' "$second" > "$OUT/note.txt"
echo '{{"type":"result","subtype":"success","session_id":"plan-session","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
    );
    let path = bin.join("claude");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_note_to_a_running_plan_is_typed_into_its_session_and_shows_in_its_log() {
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
    wait_for("the plan's turn to run", || out.join("turn").exists());
    wait_for("the plan's session to take live notes", || {
        server.get(&run_url).json()["state"] == "running"
    });

    let noted = server.write("POST", &run_url, Some(r#"{"note":"Keep it to one card."}"#));
    assert_eq!(noted.status, 200, "{}", noted.body);
    assert_eq!(noted.json()["live"], true, "{}", noted.body);
    wait_for("the note to reach the session", || {
        out.join("note.txt").exists()
    });
    let typed = fs::read_to_string(out.join("note.txt")).unwrap();
    assert!(typed.contains("Keep it to one card."), "{typed}");

    wait_for("the plan to end", || {
        server.get(&run_url).json()["state"] == "ended"
    });
    let notes = server.logged_notes(&format!("{run_url}/log"));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["text"], "Keep it to one card.");
    assert_eq!(notes[0]["noteWay"], "live");
}
