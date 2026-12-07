//! "Run now" while another run holds the only execution slot is accepted and queued, and the
//! scheduler starts it when the slot frees; a person can cancel a queued run; a reason that is
//! not capacity (a rate-limited provider) still refuses. The provider is a stand-in `claude`
//! script on `PATH`, so this test lives in its own binary.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::business::store::watch::WatchMode;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::server::{self, ServeConfig};
use chrono::{TimeZone, Utc};
use serde_json::{Value, json};
use tokio::sync::oneshot;

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 29, 9, 0, 0).unwrap()
}

/// The stand-in provider: each launch takes the next number N, records `startedN`, and ends
/// when the test creates `goN`.
fn write_fake_claude(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
N=1
while ! mkdir "$OUT/launch$N" 2>/dev/null; do N=$((N+1)); done
echo '{{"type":"system","subtype":"init","session_id":"stand-in-'$N'"}}'
touch "$OUT/started$N"
i=0
while [ ! -f "$OUT/go$N" ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done
echo '{{"type":"result","subtype":"success"}}'
"#,
        out = out.display(),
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
    cards: Vec<i64>,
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
        let mut cards = Vec::new();
        for name in ["First", "Second"] {
            let agent = store
                .register_agent(
                    &project,
                    name,
                    board_core::business::store::AgentRoles::NONE,
                    Some("claude-code"),
                    now(),
                )
                .unwrap();
            let task = NewTask {
                title: name.into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\ndo it"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            };
            let id = store.create_task(&project, task, now()).unwrap().id;
            store
                .assign_task_agent(
                    &project,
                    id,
                    Some(&agent.id),
                    &board_core::system::runs::state::overlay_tasks,
                    now(),
                )
                .unwrap();
            store
                .move_work_task_for_user(
                    &project,
                    id,
                    Column::Doing,
                    ChangeContext {
                        actor: Actor::Human,
                        reason: String::new(),
                    },
                    now(),
                )
                .unwrap();
            cards.push(id);
        }
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        write_fake_claude(&bin, &out);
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
            cards,
            stop: Some(stop_tx),
            handle: Some(handle),
        }
    }

    fn post(&self, card: usize, action: &str) -> (u16, String) {
        let mut response = ureq::post(&format!(
            "{}/api/projects/{}/tasks/{}/{action}",
            self.base, self.project, self.cards[card]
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

    fn run_state(&self, card: usize) -> String {
        let text = ureq::get(&format!(
            "{}/api/projects/{}/tasks/{}/run",
            self.base, self.project, self.cards[card]
        ))
        .call()
        .unwrap()
        .body_mut()
        .read_to_string()
        .unwrap();
        let state: Value = serde_json::from_str(&text).unwrap();
        state["state"].as_str().unwrap().to_owned()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn set_provider_wait(&self, until: Option<i64>) {
        let db = rusqlite::Connection::open(self.home.path().join("agboard.db")).unwrap();
        match until {
            Some(until) => db
                .execute(
                    "INSERT OR REPLACE INTO scheduler_provider_wait (provider, retry_at)
                     VALUES ('claude_code', ?1)",
                    [until],
                )
                .unwrap(),
            None => db
                .execute("DELETE FROM scheduler_provider_wait", [])
                .unwrap(),
        };
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        for n in 1..=4 {
            let _ = std::fs::write(self.out.join(format!("go{n}")), "");
        }
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn run_now_behind_a_running_session_is_queued_and_starts_when_the_slot_frees() {
    let board = Board::start();

    // A rate-limited provider is not a capacity reason: the run is refused with it.
    board.set_provider_wait(Some(Utc::now().timestamp() + 3600));
    let (status, body) = board.post(0, "run");
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("rate-limited"), "{body}");
    board.set_provider_wait(None);

    // The first card takes the only slot.
    let (status, body) = board.post(0, "run");
    assert_eq!(status, 202, "{body}");
    board.wait_for("the first session", |b| b.out.join("started1").exists());

    // The second card is accepted and waits; a duplicate request is refused.
    let (status, body) = board.post(1, "run");
    assert_eq!(status, 202, "{body}");
    assert_eq!(board.run_state(1), "queued");
    let (status, body) = board.post(1, "run");
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("already queued"), "{body}");
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!board.out.join("started2").exists(), "it started too early");

    // A person can cancel the queued run, and queue it again. The canceled run ends as a stop,
    // with its time, and the answer shows it.
    let (status, body) = board.post(1, "run/stop");
    assert_eq!(status, 200, "{body}");
    let stopped: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(stopped["run"]["state"], "ended", "{body}");
    assert_eq!(stopped["run"]["stopped"], true, "{body}");
    assert!(stopped["run"]["endedAt"].is_i64(), "{body}");
    assert_eq!(board.run_state(1), "ended");
    let (status, body) = board.post(1, "run");
    assert_eq!(status, 202, "{body}");
    assert_eq!(board.run_state(1), "queued");

    // When the first run ends, the queued one starts.
    std::fs::write(board.out.join("go1"), "").unwrap();
    board.wait_for("the queued session", |b| b.out.join("started2").exists());
    board.wait_for("it to run", |b| b.run_state(1) == "running");
    std::fs::write(board.out.join("go2"), "").unwrap();
    board.wait_for("it to end", |b| b.run_state(1) == "ended");
}
