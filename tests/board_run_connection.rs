//! A session started with "Run now" works under a connection the board opens for its agent:
//! the secret reaches the session in its environment only, the session can update its own
//! card with the real `agboard` CLI but no other agent's, and the connection is revoked when the
//! run ends. The provider is a stand-in `claude` script on `PATH` that runs the real CLI.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::business::store::watch::WatchMode;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use board_core::server::{self, ServeConfig};
use board_core::system::runs::state::view;
use chrono::{TimeZone, Utc};
use serde_json::{Value, json};
use tokio::sync::oneshot;

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 29, 9, 0, 0).unwrap()
}

fn new_task(title: &str) -> NewTask {
    NewTask {
        title: title.into(),
        description:
            "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it\n"
                .into(),
        assignee: Assignee::Ai,
        actor: Actor::Human,
        draft: None,
    }
}

const NOTE: &str = "confirmed the board connection";

/// The stand-in provider: it records what it was given, then waits for `go` so the test can
/// look at the live connection, then updates its own card and another agent's card.
fn write_fake_claude(bin: &Path, out: &Path, home: &Path, own: i64, other: i64) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
printf '%s\n' "$@" > "$OUT/args.txt"
printf '%s' "${{AGBOARD_CONNECTION_SECRET:+set}}" > "$OUT/envset.txt"
case "$*" in *conn_*) echo leaked > "$OUT/leak.txt";; esac
sid=x
prev=
for a in "$@"; do
  case "$prev" in --session-id|--resume) sid="$a" ;; esac
  prev="$a"
done
echo '{{"type":"system","subtype":"init","session_id":"'"$sid"'"}}'
touch "$OUT/started"
i=0
while [ ! -f "$OUT/go" ] && [ $i -lt 200 ]; do sleep 0.1; i=$((i+1)); done
export AGBOARD_HOME="{home}" AGBOARD_AUTOSTART=0 AGBOARD_OPEN_BROWSER=0 AGBOARD_WATCH=poll
AGBOARD="{agboard}"
"$AGBOARD" --project Alpha mv {own} doing --actor ai > "$OUT/own_move.txt" 2>&1; echo $? >> "$OUT/own_move.txt"
"$AGBOARD" --project Alpha state {own} running --actor ai > "$OUT/own_state.txt" 2>&1; echo $? >> "$OUT/own_state.txt"
"$AGBOARD" --project Alpha history add {own} --reason "{NOTE}" > "$OUT/own_note.txt" 2>&1; echo $? >> "$OUT/own_note.txt"
"$AGBOARD" --project Alpha state {other} running --actor ai > "$OUT/other_state.txt" 2>&1; echo $? >> "$OUT/other_state.txt"
echo '{{"type":"result","subtype":"success","session_id":"'"$sid"'","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
        home = home.display(),
        agboard = env!("CARGO_BIN_EXE_agboard"),
    );
    let path = bin.join("claude");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Board {
    home: tempfile::TempDir,
    out: PathBuf,
    base: String,
    token: String,
    project: ProjectId,
    store: FileStore,
    own: i64,
    other: i64,
    stop: Option<oneshot::Sender<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Board {
    fn start() -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        let workspace = std::fs::canonicalize(&workspace).unwrap();
        store.bind_folder(&project, &workspace).unwrap();
        let mut ids = Vec::new();
        for name in ["Coder", "Other"] {
            let agent = store
                .register_agent(
                    &project,
                    name,
                    board_core::business::store::AgentRoles::NONE,
                    Some("claude-code"),
                    now(),
                )
                .unwrap();
            let id = store
                .create_task(&project, new_task(name), now())
                .unwrap()
                .id;
            store
                .assign_task_agent(
                    &project,
                    id,
                    Some(&agent.id),
                    &board_core::system::runs::state::overlay_tasks,
                    now(),
                )
                .unwrap();
            // The own card waits in Todo: the board moves it when the session starts.
            store
                .move_work_task_for_user(
                    &project,
                    id,
                    if name == "Coder" {
                        Column::Todo
                    } else {
                        Column::Doing
                    },
                    ChangeContext {
                        actor: Actor::Human,
                        reason: String::new(),
                    },
                    now(),
                )
                .unwrap();
            ids.push(id);
        }
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        // The workspace is the session's working directory, so the CLI finds the project there.
        write_fake_claude(&bin, &out, home.path(), ids[0], ids[1]);
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        // One test per process: nothing else reads the environment meanwhile.
        unsafe { std::env::set_var("PATH", path) };
        // Our own agent is the board's binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        let dir = home.path().to_path_buf();
        let handle = std::thread::spawn(move || {
            server::run_until_in(
                &dir,
                WatchMode::Poll,
                ServeConfig { port: 0 },
                async move {
                    let _ = stop_rx.await;
                },
                move |addr| {
                    let _ = ready_tx.send(format!("http://127.0.0.1:{}", addr.port()));
                },
            )
            .unwrap();
        });
        let base = ready_rx.recv().unwrap();
        let html = ureq::get(&format!("{base}/"))
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap();
        let marker = r#"name="agboard-token" content=""#;
        let start = html.find(marker).expect("page token meta") + marker.len();
        let end = html[start..].find('"').unwrap() + start;
        let token = html[start..end].to_owned();
        Board {
            home,
            out,
            base,
            token,
            project,
            store,
            own: ids[0],
            other: ids[1],
            stop: Some(stop_tx),
            handle: Some(handle),
        }
    }

    fn run_now(&self) {
        let (status, body) = self.post_run();
        assert_eq!(status, 202, "{body}");
    }

    fn post_run(&self) -> (u16, String) {
        let mut response = ureq::post(&format!(
            "{}/api/projects/{}/tasks/{}/run",
            self.base, self.project, self.own
        ))
        .config()
        .http_status_as_error(false)
        .build()
        .header("Origin", &self.base)
        .header("Sec-Fetch-Site", "same-origin")
        .header("X-Agboard-Token", &self.token)
        .header("Content-Type", "application/json")
        .send(json!({}).to_string())
        .unwrap();
        let status = response.status().as_u16();
        (status, response.body_mut().read_to_string().unwrap())
    }

    fn run_state(&self) -> Value {
        let text = ureq::get(&format!(
            "{}/api/projects/{}/tasks/{}/run",
            self.base, self.project, self.own
        ))
        .call()
        .unwrap()
        .body_mut()
        .read_to_string()
        .unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn connection(&self) -> Option<board_core::business::store::ConnectionView> {
        let agent = self.store.task(&self.project, self.own).unwrap().agent_id;
        self.store
            .list_agents(&self.project)
            .unwrap()
            .into_iter()
            .find(|a| Some(&a.id) == agent.as_ref())
            .unwrap()
            .connection
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = std::fs::write(self.out.join("go"), "");
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn a_run_now_session_updates_only_its_own_card_and_its_connection_ends_with_the_run() {
    let board = Board::start();
    // A valid connection the agent already has does not block the board's run, and the run
    // does not cut it off.
    let agent = board
        .store
        .task(&board.project, board.own)
        .unwrap()
        .agent_id
        .unwrap();
    let existing = board
        .store
        .open_board_connection(
            &board.project,
            &agent,
            "claude-code",
            "claude:1",
            Utc::now(),
        )
        .unwrap()
        .connection
        .id;

    board.run_now();
    board.wait_for("the session to start", |b| b.out.join("started").exists());
    // The card resolves to its live session: the provider's id, the pid, and a fingerprint.
    board.wait_for("the session id to be saved", |b| {
        // Our own agent chooses the id of a new Claude session itself.
        b.run_state()["session"]["nativeId"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    });
    let session = board.run_state()["session"].clone();
    assert_eq!(session["phase"], "execution");
    assert_eq!(session["state"], "running");
    assert!(session["pid"].as_u64().is_some_and(|pid| pid > 0));
    assert!(
        session["fingerprint"]
            .as_str()
            .is_some_and(|f| !f.is_empty())
    );
    // A second run of the same card is refused while this one is active.
    let (status, body) = board.post_run();
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("already running"), "{body}");
    let first = board.connection().expect("the board's connection");
    assert_eq!(first.session_label, "board run");
    // The board put the Todo card in Doing when the process started, with one history line. The
    // run state is derived from the run, and the card file keeps its stored value.
    let started = view::task(&board.store, &board.project, board.own).unwrap();
    assert_eq!(started.task_status, Column::Doing);
    assert_eq!(started.agent_status, RunState::Running);
    assert_eq!(started.run_connection_id, None);
    let started_lines = started
        .history
        .iter()
        .filter(|e| {
            let line = format!("{e:?}");
            line.contains("The board started the agent")
                || line.contains("ボードがエージェントを起動した")
        })
        .count();
    assert_eq!(started_lines, 1, "{:?}", started.history);
    std::fs::write(board.out.join("go"), "").unwrap();
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");

    // The secret reached the session in its environment, never in its arguments.
    assert_eq!(board.read("envset.txt"), "set");
    assert!(!board.out.join("leak.txt").exists(), "secret in arguments");
    // No file in the data area holds a secret; only digests are stored.
    // The database is read through SQLite, from a copy: opening and closing its files directly
    // would drop this process's SQLite locks on them, and another process could then truncate
    // the shared memory this process still has mapped. The copy is in `out`, so the scan below reads it.
    let database = board.home.path().join("agboard.db");
    let copy = board.out.join("agboard-copy.db");
    rusqlite::Connection::open(&database)
        .unwrap()
        .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
        .unwrap();
    let mut files = Vec::new();
    files_under(board.home.path(), &mut files);
    for file in files.into_iter().filter(|f| {
        let name = f.file_name().unwrap().to_string_lossy();
        let live_database = f.parent() == Some(board.home.path()) && name.starts_with("agboard.db");
        !f.starts_with(board.home.path().join("bin")) && !live_database
    }) {
        let bytes = std::fs::read(&file).unwrap();
        assert!(
            !String::from_utf8_lossy(&bytes).contains("conn_"),
            "a secret was written to {file:?}"
        );
    }
    // Own card: the move and the state change the board already made succeed as no change, and
    // the work note went through.
    assert!(
        board.read("own_move.txt").ends_with("0\n"),
        "{}",
        board.read("own_move.txt")
    );
    assert!(
        board.read("own_state.txt").ends_with("0\n"),
        "{}",
        board.read("own_state.txt")
    );
    assert!(
        board.read("own_note.txt").ends_with("0\n"),
        "{}",
        board.read("own_note.txt")
    );
    let own = view::task(&board.store, &board.project, board.own).unwrap();
    assert!(
        own.history.iter().any(|e| format!("{e:?}").contains(NOTE)),
        "the work note is in the history"
    );
    // Only the note was added after the start: the end of the run writes no pause.
    assert_eq!(
        own.history.len(),
        started.history.len() + 1,
        "{:?}",
        own.history
    );
    assert_eq!(own.task_status, Column::Doing);
    // Another agent's card is refused and untouched.
    let other_out = board.read("other_state.txt");
    assert!(!other_out.ends_with("0\n"), "{other_out}");
    assert!(
        other_out.contains("not assigned to this session"),
        "{other_out}"
    );
    let other = view::task(&board.store, &board.project, board.other).unwrap();
    assert_eq!(other.agent_status, RunState::Idle);

    // The run ended: its connection is revoked and the card shows that the run ended with the
    // conditions unmet. The agent's earlier session connection is still the live one.
    let only_existing = |b: &Board| b.connection().map(|c| c.id) == Some(existing.clone());
    assert!(only_existing(&board));
    assert_eq!(own.agent_status, RunState::Paused);

    // The next start gets a fresh connection.
    std::fs::remove_file(board.out.join("go")).unwrap();
    std::fs::remove_file(board.out.join("started")).unwrap();
    board.run_now();
    board.wait_for("the second session to start", |b| {
        b.out.join("started").exists()
    });
    let second = board.connection().expect("a fresh connection");
    assert_ne!(second.id, first.id);
    assert_ne!(second.id, existing);
    std::fs::write(board.out.join("go"), "").unwrap();
    board.wait_for("the second run to end", only_existing);
}
