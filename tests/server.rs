//! Integration tests for the web server.

#[path = "support/detail_lines.rs"]
mod detail_lines;
#[path = "support/qa.rs"]
mod qa;
#[path = "support/serve_process.rs"]
mod serve_process;
#[path = "support/server_thread.rs"]
mod server_thread;

use std::path::Path;
use std::process::Command;

/// Compile the real `build.rs` and run it against `manifest_dir`, the way
/// Cargo would: `CARGO_MANIFEST_DIR` points at the crate root.
fn run_build_script(manifest_dir: &Path) -> std::process::Output {
    let scratch = tempfile::tempdir().unwrap();
    let exe = scratch.path().join("build_script");
    let compiled = Command::new("rustc")
        .args(["--edition", "2024", "--crate-name", "build_script", "-o"])
        .arg(&exe)
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/build.rs"))
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "build.rs does not compile: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    // The script writes its chunk table into OUT_DIR: point it at a scratch
    // folder, so the real build's table is never overwritten.
    Command::new(&exe)
        .env("CARGO_MANIFEST_DIR", manifest_dir)
        .env("OUT_DIR", scratch.path())
        .output()
        .unwrap()
}

fn fake_manifest(files: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    // The build script also reads the brand and hashes the plugin folder.
    std::fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/brand.toml"),
        dir.path().join("brand.toml"),
    )
    .unwrap();
    let plugin = dir
        .path()
        .join("plugins")
        .join(remote_agent_project::brand::PLUGIN);
    std::fs::create_dir_all(&plugin).unwrap();
    std::fs::write(plugin.join("plugin.json"), "{}").unwrap();
    for rel in files {
        let path = dir.path().join("web/dist").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
    dir
}

#[test]
fn build_script_stops_the_build_without_the_web_assets() {
    let dir = fake_manifest(&[]);
    let out = run_build_script(dir.path());
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Run \"pnpm --dir web build\" first."),
        "{stderr}"
    );
}

#[test]
fn build_script_stops_the_build_when_one_asset_is_missing() {
    let dir = fake_manifest(&["logo.png", "logo-white.png"]);
    let out = run_build_script(dir.path());
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("index.html"), "{stderr}");
    assert!(
        stderr.contains("Run \"pnpm --dir web build\" first."),
        "{stderr}"
    );
}

#[test]
fn build_script_stops_the_build_when_the_white_logo_is_missing() {
    let dir = fake_manifest(&["index.html", "logo.png"]);
    let out = run_build_script(dir.path());
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("logo-white.png"), "{stderr}");
    assert!(
        stderr.contains("Run \"pnpm --dir web build\" first."),
        "{stderr}"
    );
}

#[test]
fn build_script_passes_and_watches_the_dist_directory_when_built() {
    let dir = fake_manifest(&[
        "logo.png",
        "logo-white.png",
        "home-icon-180.png",
        "home-icon-192.png",
        "home-icon-512.png",
        "access/index.html",
        "access/entry.js",
        "assets/app-A.js",
        "assets/app-A.js.gz",
        "sandbox/sandbox-S.js",
        "sandbox/sandbox-S.js.gz",
    ]);
    let dist = dir.path().join("web/dist");
    std::fs::write(
        dist.join("index.html"),
        r#"<script src="/assets/app-A.js">"#,
    )
    .unwrap();
    let out = run_build_script(dir.path());
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("cargo:rerun-if-changed=web/dist"),
        "{stdout}"
    );
}

// ---------------------------------------------------------------- harness

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeZone, Utc};
use remote_agent_project::domain::{
    Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState,
};
use remote_agent_project::error::CliError;
use remote_agent_project::file_store::FileStore;
use remote_agent_project::file_store::watch::WatchMode;
use remote_agent_project::server::{ServeConfig, run_until_in};

// RAP_HOME is process-global. It is only needed while a server starts (the
// server captures its paths then), so the lock is released once it is ready.
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn with_home<T>(home: &Path, f: impl FnOnce() -> T) -> T {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: access to the environment is serialized by ENV_LOCK.
    unsafe { std::env::set_var("RAP_HOME", home) };
    let result = f();
    // SAFETY: as above.
    unsafe { std::env::remove_var("RAP_HOME") };
    result
}

fn t(minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 2, 1, minute, 0).unwrap()
}

fn store_in(home: &Path) -> FileStore {
    FileStore::open(&home.join("shared"))
}

/// A TASK.md body that the file store accepts.
const BODY: &str =
    "---\nacceptance:\n  - id: AC-1\n    text: Done\n    done: false\n---\n\nSome details\n";

/// The ID of the project named "main" in the data directory `home`.
fn main_id(home: &Path) -> ProjectId {
    store_in(home).project_by_name("main").unwrap().id
}

/// A temporary board with one user task and two AI tasks in distinct states.
fn board_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let store = store_in(home.path());
    let main = store.create_project("main", t(0)).unwrap().id;
    let add = |title: &str, assignee| {
        store
            .create_task(
                &main,
                NewTask {
                    title: title.into(),
                    description: BODY.into(),
                    assignee,
                    actor: match assignee {
                        Assignee::Ai => Actor::Human,
                        Assignee::Human => Actor::Human,
                    },
                    draft: None,
                },
                t(1),
            )
            .unwrap()
    };
    let _first = add("First task", Assignee::Human);
    let second = add("Second task", Assignee::Ai);
    let third = add("Third task", Assignee::Ai);
    let context = |reason: &str| ChangeContext {
        actor: Actor::Ai,
        reason: reason.into(),
    };
    store
        .move_work_task(&main, second.id, Column::Doing, context("Start"), t(4))
        .unwrap();
    store
        .move_work_task(&main, third.id, Column::Doing, context("Start"), t(5))
        .unwrap();
    store
        .set_agent_status(
            &main,
            second.id,
            RunState::Running,
            context("Inspect"),
            // Recent, so the idle-run sweep at startup leaves it running.
            Utc::now(),
        )
        .unwrap();
    qa::ask_choices(&store, &main, third.id, "Waiting for review", two_choices());
    home
}

fn task_ids(home: &Path) -> Vec<i64> {
    let mut ids: Vec<i64> = store_in(home)
        .board(&main_id(home))
        .unwrap()
        .tasks
        .iter()
        .map(|c| c.id)
        .collect();
    ids.sort();
    ids
}

struct Running {
    addr: SocketAddr,
    /// `/api/projects/<id of "main">`, or empty when the data has no such project.
    base: String,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    handle: Option<JoinHandle<Result<(), CliError>>>,
}

impl Running {
    /// Start a server for the data directory `home` on `port` (0 = any) and
    /// wait until it is ready, or return the error it stopped with.
    fn start(home: &Path, port: u16) -> Result<Running, CliError> {
        // The data area is passed in, so servers start in parallel without
        // touching RAP_HOME, and the poll watch starts without FSEvents.
        let data_dir = home.to_path_buf();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
        let handle = std::thread::spawn(move || {
            run_until_in(
                &data_dir,
                WatchMode::Poll,
                ServeConfig { port },
                async move {
                    let _ = stop_rx.await;
                },
                move |addr| {
                    let _ = ready_tx.send(addr);
                },
            )
        });
        match server_thread::wait_ready(&ready_rx, stop_tx, handle) {
            Ok(started) => Ok(Running {
                addr: started.ready,
                base: FileStore::open(&home.join("shared"))
                    .project_by_name("main")
                    .map(|project| format!("/api/projects/{}", project.id))
                    .unwrap_or_default(),
                stop: Some(started.stop),
                handle: Some(started.handle),
            }),
            Err(result) => Err(result.expect_err("stopped without becoming ready")),
        }
    }

    fn port(&self) -> u16 {
        self.addr.port()
    }

    /// A path below the "main" project's API.
    fn api(&self, rest: &str) -> String {
        format!("{}{rest}", self.base)
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    /// The headers a page served by this server sends for a delete.
    fn page_headers(&self, token: &str) -> Vec<(String, String)> {
        vec![
            ("Origin".into(), format!("http://127.0.0.1:{}", self.port())),
            ("Sec-Fetch-Site".into(), "same-origin".into()),
            ("X-Rap-Token".into(), token.into()),
        ]
    }

    /// Fetch the session token the way a browser would, from `GET /`.
    fn token(&self) -> String {
        let page = self.get("/");
        let marker = "name=\"rap-token\" content=\"";
        let start = page.body.find(marker).expect("token meta tag") + marker.len();
        page.body[start..start + 64].to_string()
    }

    fn get(&self, path: &str) -> Reply {
        self.send("GET", path, &[])
    }

    fn send(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> Reply {
        let owned: Vec<(String, String)> = headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self.send_owned(method, path, &owned)
    }

    fn send_owned(&self, method: &str, path: &str, headers: &[(String, String)]) -> Reply {
        let mut builder = ureq::http::Request::builder()
            .method(method)
            .uri(self.url(path));
        for (name, value) in headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        let mut response = agent.run(builder.body(()).unwrap()).unwrap();
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .map(|v| v.to_str().unwrap().to_string())
        };
        let content_type = header("content-type");
        let cache_control = header("cache-control");
        let status = response.status().as_u16();
        let body = response.body_mut().read_to_string().unwrap_or_default();
        Reply {
            status,
            content_type,
            cache_control,
            body,
        }
    }

    fn send_json(&self, method: &str, path: &str, body: &str, token: Option<&str>) -> Reply {
        let mut builder = ureq::http::Request::builder()
            .method(method)
            .uri(self.url(path))
            .header("Content-Type", "application/json");
        if let Some(token) = token {
            for (name, value) in self.page_headers(token) {
                builder = builder.header(name, value);
            }
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let mut response = agent.run(builder.body(body.to_string()).unwrap()).unwrap();
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_string());
        let cache_control = response
            .headers()
            .get("cache-control")
            .map(|v| v.to_str().unwrap().to_string());
        let body = response.body_mut().read_to_string().unwrap_or_default();
        Reply {
            status,
            content_type,
            cache_control,
            body,
        }
    }

    fn delete_as_page(&self, id: i64) -> Reply {
        let headers = self.page_headers(&self.token());
        self.send_owned("DELETE", &self.api(&format!("/tasks/{id}")), &headers)
    }

    /// Open `GET /api/events` and wait for the `ready` event.
    fn events(&self) -> EventStream {
        let mut stream = TcpStream::connect(self.addr).unwrap();
        write!(
            stream,
            "GET /api/events HTTP/1.1\r\nHost: {}\r\nAccept: text/event-stream\r\n\r\n",
            self.addr
        )
        .unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(50)))
            .unwrap();
        let mut events = EventStream {
            stream,
            received: String::new(),
        };
        events.wait_for("event: ready", Duration::from_secs(2));
        events
    }

    fn stop(mut self) -> Result<(), CliError> {
        self.shutdown()
    }

    fn shutdown(&mut self) -> Result<(), CliError> {
        match self.handle.take() {
            Some(handle) => match server_thread::finish(self.stop.take(), handle) {
                Some(result) => result.expect("server thread panicked"),
                None => Ok(()),
            },
            None => Ok(()),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

struct Reply {
    status: u16,
    content_type: Option<String>,
    cache_control: Option<String>,
    body: String,
}

struct EventStream {
    stream: TcpStream,
    received: String,
}

impl EventStream {
    fn try_wait_for(&mut self, needle: &str, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        let mut chunk = [0u8; 4096];
        while Instant::now() < deadline {
            if self.received.contains(needle) {
                return true;
            }
            match self.stream.read(&mut chunk) {
                Ok(0) => return self.received.contains(needle),
                Ok(n) => self
                    .received
                    .push_str(&String::from_utf8_lossy(&chunk[..n])),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => panic!("read failed: {e}"),
            }
        }
        self.received.contains(needle)
    }

    fn wait_for(&mut self, needle: &str, within: Duration) {
        assert!(
            self.try_wait_for(needle, within),
            "did not receive {needle:?} within {within:?}; got {:?}",
            self.received
        );
    }

    fn count(&self, needle: &str) -> usize {
        self.received.matches(needle).count()
    }
}

// ---------------------------------------------------------------- pages and assets

#[test]
fn index_is_html_with_a_fresh_64_hex_token() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let page = server.get("/");
    assert_eq!(page.status, 200);
    assert_eq!(
        page.content_type.as_deref(),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(page.cache_control.as_deref(), Some("no-store"));
    assert!(!page.body.contains("{{RAP_TOKEN}}"));
    let token = server.token();
    assert_eq!(token.len(), 64);
    assert!(token.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    assert!(
        page.body
            .contains(&format!("<meta name=\"rap-token\" content=\"{token}\" />"))
    );
    let script = remote_agent_project::server::web_assets::APP_ASSETS
        .iter()
        .find(|asset| asset.name.starts_with("app-") && asset.name.ends_with(".js"))
        .unwrap();
    assert!(
        page.body
            .contains(&format!("src=\"/assets/{}\"", script.name))
    );
    assert!(page.body.contains(&format!(
        "<meta name=\"rap-build\" content=\"{}\" />",
        remote_agent_project::server::web_assets::APP_BUILD_ID
    )));
}

#[test]
fn the_token_is_stable_within_a_run_and_differs_between_runs() {
    let home = board_home();
    let first = Running::start(home.path(), 0).unwrap();
    assert_eq!(first.token(), first.token());
    let token_one = first.token();
    first.stop().unwrap();
    let second = Running::start(home.path(), 0).unwrap();
    assert_ne!(second.token(), token_one);
}

#[test]
fn logos_are_served_as_png() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("web/dist");
    for name in [
        "logo.png",
        "logo-white.png",
        "home-icon-180.png",
        "home-icon-192.png",
        "home-icon-512.png",
    ] {
        let reply = server.get(&format!("/{name}"));
        assert_eq!(reply.status, 200, "{name}");
        assert_eq!(reply.content_type.as_deref(), Some("image/png"), "{name}");
        assert_eq!(reply.cache_control.as_deref(), Some("no-store"), "{name}");
        let bytes = ureq::get(server.url(&format!("/{name}")))
            .call()
            .unwrap()
            .body_mut()
            .read_to_vec()
            .unwrap();
        assert_eq!(bytes, std::fs::read(dist.join(name)).unwrap(), "{name}");
    }
}

// ---------------------------------------------------------------- API

#[test]
fn summary_matches_the_stores_snapshot() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let reply = server.get(&server.api("/summary"));
    assert_eq!(reply.status, 200);
    assert_eq!(reply.content_type.as_deref(), Some("application/json"));

    let snapshot = store_in(home.path()).board(&main_id(home.path())).unwrap();
    let actual: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(actual["project"]["id"], snapshot.project.id.to_string());
    assert_eq!(actual["project"]["name"], "main");
    assert_eq!(actual["problems"], serde_json::json!([]));
    let tasks = actual["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), snapshot.tasks.len());
    assert_eq!(tasks.len(), 3);
    for (task, stored) in tasks.iter().zip(&snapshot.tasks) {
        assert_eq!(task["id"], stored.id);
        assert_eq!(task["title"], stored.title);
    }
    assert_eq!(tasks[2]["pendingReason"], "Waiting for review");
    let epics = actual["epics"].as_array().unwrap();
    let ids: Vec<&str> = epics.iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["BUG", "ENHANCEMENT"]);
    for epic in epics {
        assert_eq!(
            epic["progress"],
            serde_json::json!({"todo": 0, "doing": 0, "done": 0, "archived": 0, "total": 0})
        );
    }
}

#[test]
fn summary_reflects_changes_made_after_the_server_started() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    store_in(home.path())
        .create_task(
            &main_id(home.path()),
            NewTask {
                title: "Late task".into(),
                description: BODY.into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t(10),
        )
        .unwrap();
    // A save made outside the server is seen after the watcher's short quiet
    // period (AC-3), so the read waits for it instead of assuming it.
    let deadline = Instant::now() + Duration::from_secs(3);
    let actual = loop {
        let actual: serde_json::Value =
            serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
        if actual["tasks"].as_array().unwrap().len() == 4 || Instant::now() > deadline {
            break actual;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(actual["tasks"].as_array().unwrap().len(), 4);
}

#[test]
fn protected_api_creates_moves_and_answers_questions_with_full_history() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let mut events = server.events();
    let denied = server.send_json(
        "POST",
        &server.api("/tasks"),
        r#"{"title":"Denied","description":"","assignee":"ai","actor":"ai"}"#,
        None,
    );
    assert_eq!(denied.status, 403);
    let token = server.token();
    let created = server.send_json(
        "POST",
        &server.api("/tasks"),
        r#"{"title":"New work","description":"---\nacceptance:\n  - id: AC-1\n    text: Done\n    done: false\n---\n\nSome details\n","assignee":"ai","actor":"ai"}"#,
        Some(&token),
    );
    assert_eq!(created.status, 201, "{}", created.body);
    let moved = server.send_json(
        "POST",
        &server.api("/tasks/4/move"),
        r#"{"taskStatus":"doing","actor":"ai","reason":"Start"}"#,
        Some(&token),
    );
    assert_eq!(moved.status, 200, "{}", moved.body);
    let pending = server.send_json(
        "POST",
        &server.api("/tasks/4/agent-status"),
        r#"{"agentStatus":"awaiting_answer","actor":"ai","reason":"Need direction"}"#,
        Some(&token),
    );
    assert_eq!(pending.status, 422, "{}", pending.body);
    let choices = server.send_json(
        "POST",
        &server.api("/tasks/4/agent-status"),
        r#"{"agentStatus":"idle","actor":"ai","reason":"r","choices":[{"id":"a","label":"Plan A"}]}"#,
        Some(&token),
    );
    assert_eq!(choices.status, 422, "{}", choices.body);
    let store = store_in(home.path());
    qa::ask_choices(
        &store,
        &main_id(home.path()),
        4,
        "Need direction",
        qa::choices(&[("a", "Plan A"), ("b", "Plan B")]),
    );
    let body = r#"{"answers":[{"questionId":"Q-2","choiceId":"a","text":"Proceed with A"}]}"#;
    let answered = server.send_json("POST", &server.api("/messages/answers"), body, Some(&token));
    assert_eq!(answered.status, 200, "{}", answered.body);
    let board: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
    assert_eq!(board["tasks"][3]["agentStatus"], "idle");

    // Reads and withdrawal of project questions.
    let listed = server.get(&server.api("/messages?status=closed"));
    assert_eq!(listed.status, 200, "{}", listed.body);
    let listed: serde_json::Value = serde_json::from_str(&listed.body).unwrap();
    assert!(
        listed["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q["id"] == "Q-2")
    );
    let one = server.get(&server.api("/messages/Q-2"));
    assert_eq!(one.status, 200, "{}", one.body);
    assert!(one.body.contains("Proceed with A"), "{}", one.body);
    assert_eq!(server.get(&server.api("/messages/Q-99")).status, 404);
    let open = qa::ask_choices(
        &store,
        &main_id(home.path()),
        4,
        "Ship now?",
        qa::choices(&[("a", "Yes"), ("b", "No")]),
    );
    // A person withdraws a request, not a question.
    let path = format!("/messages/{}/withdraw", open.id);
    let refused = server.send_json("POST", &server.api(&path), "", Some(&token));
    assert_eq!(refused.status, 403, "{}", refused.body);
    assert!(refused.body.contains("ai_only"), "{}", refused.body);
    store
        .withdraw_message(
            &main_id(home.path()),
            &open.id,
            remote_agent_project::domain::Actor::Ai,
            chrono::Utc::now(),
        )
        .unwrap();
    let detail = server.get(&server.api(&format!("/messages/{}", open.id)));
    assert!(detail.body.contains("\"withdrawn\""), "{}", detail.body);
    // Created, started, asked and answered Q-2, asked and withdrew Q-3.
    let task = store.task(&main_id(home.path()), 4).unwrap();
    assert_eq!(task.history.len(), 6, "{:?}", task.history);
    assert!(events.try_wait_for("event: changed", Duration::from_secs(1)));
}

#[test]
fn archive_api_has_separate_reads_bulk_operation_restore_and_delete_guard() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let mut events = server.events();

    let archived = server.send_json("POST", &server.api("/tasks/1/archive"), "", Some(&token));
    assert_eq!(archived.status, 200, "{}", archived.body);
    let task: serde_json::Value = serde_json::from_str(&archived.body).unwrap();
    assert!(task["task"]["archivedAt"].is_string());
    assert!(events.try_wait_for("event: changed", Duration::from_secs(1)));

    let board: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
    assert!(
        !board["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == 1)
    );
    let archive: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/archive")).body).unwrap();
    assert_eq!(archive["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(archive["tasks"][0]["id"], 1);

    let restored = server.send_json("POST", &server.api("/tasks/1/restore"), "", Some(&token));
    assert_eq!(restored.status, 200, "{}", restored.body);
    assert!(restored.body.contains("\"archivedAt\":null"));

    let moved = server.send_json(
        "POST",
        &server.api("/tasks/1/move"),
        r#"{"taskStatus":"done","reason":"Finish"}"#,
        Some(&token),
    );
    assert_eq!(moved.status, 200, "{}", moved.body);
    let bulk = server.send_json(
        "POST",
        &server.api("/tasks/archive-done"),
        r#"{"ids":[1]}"#,
        Some(&token),
    );
    assert_eq!(bulk.status, 200, "{}", bulk.body);
    let body: serde_json::Value = serde_json::from_str(&bulk.body).unwrap();
    assert_eq!(body["archivedCount"], 1);

    let ordinary_delete = server.delete_as_page(2);
    assert_eq!(ordinary_delete.status, 409, "{}", ordinary_delete.body);
    let physical = server.delete_as_page(1);
    assert_eq!(physical.status, 204, "{}", physical.body);
    assert_eq!(server.get(&server.api("/archive")).status, 200);
    let archive: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/archive")).body).unwrap();
    assert!(archive["tasks"].as_array().unwrap().is_empty());
}

#[test]
fn archive_api_lists_newest_archived_first_with_ties_by_higher_id() {
    let home = board_home();
    let project = main_id(home.path());
    let store = store_in(home.path());
    // Archived oldest-id-first at different times; tasks 1 and 3 share one time.
    store.archive_task(&project, 1, t(20)).unwrap();
    store.archive_task(&project, 2, t(30)).unwrap();
    store.archive_task(&project, 3, t(20)).unwrap();
    let server = Running::start(home.path(), 0).unwrap();
    let archive: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/archive")).body).unwrap();
    let ids: Vec<i64> = archive["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, vec![2, 3, 1]);
}

#[test]
fn archive_api_resolves_the_epics_of_archived_tasks_in_the_same_response() {
    use remote_agent_project::file_store::model::NewEpic;
    use remote_agent_project::file_store::validate::EpicId;
    let home = board_home();
    let project = main_id(home.path());
    let store = store_in(home.path());
    store
        .create_epic(
            &project,
            NewEpic {
                id: "epic-1".into(),
                name: "Archived epic".into(),
                color: Some("#3366cc".into()),
                draft: None,
                document: None,
            },
            t(12),
        )
        .unwrap();
    store
        .create_epic(
            &project,
            NewEpic {
                id: "epic-2".into(),
                name: "Live epic".into(),
                color: Some("#cc3366".into()),
                draft: None,
                document: None,
            },
            t(13),
        )
        .unwrap();
    let epic = EpicId::normalize("EPIC-1").unwrap();
    store
        .set_task_epic(&project, 1, Some(&epic), Actor::Ai, t(14))
        .unwrap();
    store
        .set_task_epic(
            &project,
            2,
            Some(&EpicId::normalize("EPIC-2").unwrap()),
            Actor::Ai,
            t(15),
        )
        .unwrap();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();

    // Task 2 stays in the board, so its epic must not appear in the archive.
    let archived = server.send_json("POST", &server.api("/tasks/1/archive"), "", Some(&token));
    assert_eq!(archived.status, 200, "{}", archived.body);

    let archive: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/archive")).body).unwrap();
    let tasks = archive["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1, "{archive}");
    assert_eq!(tasks[0]["id"], 1);
    assert_eq!(tasks[0]["epicId"], "EPIC-1");
    let epics = archive["epics"].as_array().expect("archive lists epics");
    // Only the epic of a returned task comes with the page.
    assert_eq!(epics.len(), 1, "{archive}");
    assert_eq!(epics[0]["name"], "Archived epic", "{archive}");
}

#[test]
fn archive_api_lists_no_epics_when_no_returned_task_uses_one() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let archived = server.send_json("POST", &server.api("/tasks/1/archive"), "", Some(&token));
    assert_eq!(archived.status, 200, "{}", archived.body);
    let archive: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/archive")).body).unwrap();
    let ids: Vec<&str> = archive["epics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|epic| epic["id"].as_str().unwrap())
        .collect();
    assert!(ids.is_empty(), "{archive}");
}

/// Add a second project "other" that has a task with the same number as the
/// first task of "main", and return its ID.
fn add_other_project(home: &Path) -> ProjectId {
    let store = store_in(home);
    let other = store.create_project("other", t(0)).unwrap().id;
    store
        .create_task(
            &other,
            NewTask {
                title: "Other first".into(),
                description: BODY.into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t(1),
        )
        .unwrap();
    other
}

#[test]
fn the_same_task_number_in_two_projects_never_mixes_through_the_api() {
    let home = board_home();
    let other = add_other_project(home.path());
    let main = main_id(home.path());
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let before_main = store_in(home.path()).board(&main).unwrap();

    let moved = server.send_json(
        "POST",
        &format!("/api/projects/{other}/tasks/1/move"),
        r#"{"taskStatus":"doing","actor":"ai","reason":"Start"}"#,
        Some(&token),
    );
    assert_eq!(moved.status, 200, "{}", moved.body);
    let created = server.send_json(
        "POST",
        &format!("/api/projects/{other}/tasks"),
        r#"{"title":"Second in other","description":"---\nacceptance:\n  - id: AC-1\n    text: Done\n    done: false\n---\n\nSome details\n","assignee":"ai","actor":"ai"}"#,
        Some(&token),
    );
    assert_eq!(created.status, 201, "{}", created.body);
    assert_eq!(store_in(home.path()).board(&main).unwrap(), before_main);

    let board: serde_json::Value =
        serde_json::from_str(&server.get(&format!("/api/projects/{other}/summary")).body).unwrap();
    assert_eq!(board["project"]["name"], "other");
    assert_eq!(board["tasks"].as_array().unwrap().len(), 2);
    assert_eq!(board["tasks"][0]["taskStatus"], "doing");

    // Task #3 exists only in "main": it cannot be reached through "other".
    let headers = server.page_headers(&token);
    let reply = server.send_owned(
        "DELETE",
        &format!("/api/projects/{other}/tasks/3"),
        &headers,
    );
    assert_eq!(reply.status, 404);
    assert_eq!(task_ids(home.path()), vec![1, 2, 3]);
    let archived = server.send_json("POST", &server.api("/tasks/3/archive"), "", Some(&token));
    assert_eq!(archived.status, 200, "{}", archived.body);
    let reply = server.send_owned("DELETE", &server.api("/tasks/3"), &headers);
    assert_eq!(reply.status, 204);
    assert_eq!(task_ids(home.path()), vec![1, 2]);
}

#[test]
fn a_project_that_does_not_exist_or_is_malformed_is_refused_before_any_change() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let ghost = ProjectId::generate().unwrap();
    let before = store_in(home.path()).board(&main_id(home.path())).unwrap();

    let reply = server.send_json(
        "POST",
        &format!("/api/projects/{ghost}/tasks"),
        r#"{"title":"Nowhere","description":"","assignee":"ai","actor":"ai"}"#,
        Some(&token),
    );
    assert_eq!(reply.status, 404, "{}", reply.body);
    let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body["error"]["code"], "project_not_found");

    let reply = server.send_json(
        "POST",
        "/api/projects/not-an-id/tasks",
        r#"{"title":"Nowhere","description":"","assignee":"ai","actor":"ai"}"#,
        Some(&token),
    );
    assert_eq!(reply.status, 422, "{}", reply.body);
    assert_eq!(server.get("/api/projects/not-an-id/summary").status, 422);
    // The guard still comes first: no token, no existence check.
    let reply = server.send_json(
        "POST",
        &format!("/api/projects/{ghost}/tasks"),
        r#"{"title":"Nowhere","description":"","assignee":"ai","actor":"ai"}"#,
        None,
    );
    assert_eq!(reply.status, 403);
    assert_eq!(
        store_in(home.path()).board(&main_id(home.path())).unwrap(),
        before
    );
}

#[test]
fn the_old_target_less_task_routes_do_not_exist() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    assert_eq!(server.get("/api/board").status, 404);
    let reply = server.send_json(
        "POST",
        "/api/tasks",
        r#"{"title":"Old","description":"","assignee":"ai","actor":"ai"}"#,
        Some(&token),
    );
    assert_eq!(reply.status, 404);
    let headers = server.page_headers(&token);
    assert_eq!(
        server.send_owned("DELETE", "/api/tasks/1", &headers).status,
        404
    );
    assert_eq!(task_ids(home.path()), vec![1, 2, 3]);
}

#[test]
fn health_reports_ok_and_the_process_id() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let reply = server.get("/api/health");
    assert_eq!(reply.status, 200);
    let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"ok": true, "pid": std::process::id()})
    );
}

#[test]
fn unknown_paths_are_404_and_wrong_methods_405() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    assert_eq!(server.get("/nope").status, 404);
    assert_eq!(server.get("/assets/other.js").status, 404);
    // A write-method request is guarded before the route is even matched.
    assert_eq!(
        server.send("POST", &server.api("/summary"), &[]).status,
        403
    );
    let headers = server.page_headers(&server.token());
    assert_eq!(
        server
            .send_owned("POST", &server.api("/summary"), &headers)
            .status,
        405
    );
    assert_eq!(server.send("GET", "/api/notify", &[]).status, 405);
}

#[test]
fn notify_returns_204_without_a_body() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let reply = server.send("POST", "/api/notify", &[]);
    assert_eq!(reply.status, 204);
    assert_eq!(reply.body, "");
}

// ---------------------------------------------------------------- Host guard

#[test]
fn a_foreign_host_is_403_on_every_path() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let evil = format!("evil.example:{}", server.port());
    let board = server.api("/summary");
    let task = server.api("/tasks/1");
    let requests = [
        ("GET", "/"),
        ("GET", "/assets/app.js"),
        ("GET", "/assets/app.css"),
        ("GET", board.as_str()),
        ("GET", "/api/events"),
        ("GET", "/api/health"),
        ("POST", "/api/notify"),
        ("DELETE", task.as_str()),
        ("GET", "/nope"),
        ("POST", board.as_str()),
    ];
    for (method, path) in requests {
        let reply = server.send(method, path, &[("Host", evil.as_str())]);
        assert_eq!(reply.status, 403, "{method} {path}");
        let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
        assert_eq!(body["error"]["code"], "forbidden", "{method} {path}");
        assert!(body["error"]["message"].is_string());
        assert!(body["error"]["reason"].is_string());
    }
    assert_eq!(task_ids(home.path()), vec![1, 2, 3]);
}

#[test]
fn only_the_servers_own_port_is_an_accepted_host() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let port = server.port();
    for host in [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("LOCALHOST:{port}"),
    ] {
        assert_eq!(
            server
                .send("GET", "/api/health", &[("Host", host.as_str())])
                .status,
            200,
            "{host}"
        );
    }
    for host in [
        "127.0.0.1".to_string(),
        "localhost".to_string(),
        format!("127.0.0.1:{}", port.wrapping_add(1)),
        format!("localhost.evil.example:{port}"),
        format!("127.0.0.1:{port}@evil.example"),
    ] {
        assert_eq!(
            server
                .send("GET", "/api/health", &[("Host", host.as_str())])
                .status,
            403,
            "{host}"
        );
    }
}

#[test]
fn a_request_without_a_host_header_is_403() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let mut stream = TcpStream::connect(server.addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(stream, "GET {} HTTP/1.0\r\n\r\n", server.api("/summary")).unwrap();
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    assert!(
        response.starts_with("HTTP/1.0 403") || response.starts_with("HTTP/1.1 403"),
        "{response}"
    );
}

// ---------------------------------------------------------------- delete

#[test]
fn a_delete_meeting_all_four_conditions_returns_204_and_removes_the_task() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let archive = server.send_json(
        "POST",
        &server.api("/tasks/2/archive"),
        "",
        Some(&server.token()),
    );
    assert_eq!(archive.status, 200, "{}", archive.body);
    let reply = server.delete_as_page(2);
    assert_eq!(reply.status, 204);
    assert_eq!(reply.body, "");
    assert_eq!(task_ids(home.path()), vec![1, 3]);
    let board: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
    assert_eq!(board["tasks"].as_array().unwrap().len(), 2);
}

#[test]
fn localhost_origin_and_host_also_delete() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let port = server.port();
    let host = format!("localhost:{port}");
    let origin = format!("http://localhost:{port}");
    let archived = server.send_json("POST", &server.api("/tasks/1/archive"), "", Some(&token));
    assert_eq!(archived.status, 200, "{}", archived.body);
    let reply = server.send(
        "DELETE",
        &server.api("/tasks/1"),
        &[
            ("Host", host.as_str()),
            ("Origin", origin.as_str()),
            ("Sec-Fetch-Site", "same-origin"),
            ("X-Rap-Token", token.as_str()),
        ],
    );
    assert_eq!(reply.status, 204);
    assert_eq!(task_ids(home.path()), vec![2, 3]);
}

#[test]
fn a_delete_missing_any_one_condition_is_403_and_the_task_remains() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let port = server.port();
    let origin = format!("http://127.0.0.1:{port}");
    let https_origin = format!("https://127.0.0.1:{port}");
    let wrong_token = "0".repeat(64);
    let evil_host = format!("evil.example:{port}");
    let same = Some("same-origin");

    // (case, Host, Origin, Sec-Fetch-Site, token); `None` leaves the header out.
    type Case<'a> = (
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
    );
    let o = Some(origin.as_str());
    let tok = Some(token.as_str());
    let cases: Vec<Case> = vec![
        ("no token", None, o, same, None),
        ("wrong token", None, o, same, Some(wrong_token.as_str())),
        ("short token", None, o, same, Some("abc")),
        ("no origin", None, None, same, tok),
        ("other origin", None, Some("http://evil.example"), same, tok),
        (
            "origin wrong port",
            None,
            Some("http://127.0.0.1:1"),
            same,
            tok,
        ),
        ("https origin", None, Some(https_origin.as_str()), same, tok),
        ("no fetch site", None, o, None, tok),
        ("cross-site", None, o, Some("cross-site"), tok),
        ("same-site", None, o, Some("same-site"), tok),
        ("none", None, o, Some("none"), tok),
        ("other host", Some(evil_host.as_str()), o, same, tok),
    ];
    for (name, host, origin, site, token) in cases {
        let mut headers: Vec<(&str, &str)> = Vec::new();
        if let Some(v) = host {
            headers.push(("Host", v));
        }
        if let Some(v) = origin {
            headers.push(("Origin", v));
        }
        if let Some(v) = site {
            headers.push(("Sec-Fetch-Site", v));
        }
        if let Some(v) = token {
            headers.push(("X-Rap-Token", v));
        }
        let reply = server.send("DELETE", &server.api("/tasks/1"), &headers);
        assert_eq!(reply.status, 403, "{name}");
        let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
        // A token that is present but wrong comes from an earlier server: the page asks for a reload. Anything
        // else is simply forbidden. Both are refused, and nothing is deleted.
        let expected = if name == "wrong token" || name == "short token" {
            "page_out_of_date"
        } else {
            "forbidden"
        };
        assert_eq!(body["error"]["code"], expected, "{name}");
        assert_eq!(task_ids(home.path()), vec![1, 2, 3], "{name}");
    }
}

#[test]
fn the_token_is_not_accepted_from_a_query_string() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let origin = format!("http://127.0.0.1:{}", server.port());
    let reply = server.send(
        "DELETE",
        &server.api(&format!("/tasks/1?token={token}")),
        &[
            ("Origin", origin.as_str()),
            ("Sec-Fetch-Site", "same-origin"),
        ],
    );
    assert_eq!(reply.status, 403);
    assert_eq!(task_ids(home.path()), vec![1, 2, 3]);
}

#[test]
fn deleting_a_missing_task_is_404_with_the_error_body() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let reply = server.delete_as_page(99);
    assert_eq!(reply.status, 404);
    let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"error": {
            "code": "task_not_found",
            "message": "task #99 not found.",
            "reason": "No task has ID 99. Run \"rap ls\" to see the tasks.",
        }})
    );
    for bad_id in ["abc", "0", "-1", "1.5"] {
        let headers = server.page_headers(&server.token());
        let reply = server.send_owned("DELETE", &server.api(&format!("/tasks/{bad_id}")), &headers);
        assert_eq!(reply.status, 404, "{bad_id}");
    }
    assert_eq!(task_ids(home.path()), vec![1, 2, 3]);
}

#[test]
fn the_guard_runs_before_the_existence_check() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    assert_eq!(
        server.send("DELETE", &server.api("/tasks/99"), &[]).status,
        403
    );
}

// ---------------------------------------------------------------- SSE

#[test]
fn events_start_with_ready_and_the_right_headers() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let events = server.events();
    assert!(
        events.received.starts_with("HTTP/1.1 200"),
        "{}",
        events.received
    );
    assert!(
        events
            .received
            .to_ascii_lowercase()
            .contains("content-type: text/event-stream")
    );
    let ready = format!(
        "event: ready\ndata: {{\"build\":\"{}\"}}\n\n",
        remote_agent_project::server::web_assets::APP_BUILD_ID
    );
    assert!(events.received.contains(&ready), "{}", events.received);
}

#[test]
fn notify_sends_changed_to_every_connected_client() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let mut first = server.events();
    let mut second = server.events();
    store_in(home.path())
        .create_task(
            &main_id(home.path()),
            NewTask {
                title: "Notified".into(),
                description: BODY.into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t(12),
        )
        .unwrap();
    assert_eq!(server.send("POST", "/api/notify", &[]).status, 204);
    first.wait_for(
        "event: changed\ndata: {\"instanceId\":",
        Duration::from_secs(2),
    );
    second.wait_for(
        "event: changed\ndata: {\"instanceId\":",
        Duration::from_secs(2),
    );
}

#[test]
fn each_notify_sends_one_changed() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let mut events = server.events();
    for n in 1..=3 {
        store_in(home.path())
            .create_task(
                &main_id(home.path()),
                NewTask {
                    title: format!("Notified {n}"),
                    description: BODY.into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t(12),
            )
            .unwrap();
        server.send("POST", "/api/notify", &[]);
        let deadline = Instant::now() + Duration::from_secs(2);
        while events.count("event: changed") < n && Instant::now() < deadline {
            events.try_wait_for("never-appears", Duration::from_millis(50));
        }
        assert_eq!(events.count("event: changed"), n);
    }
}

#[test]
fn a_successful_delete_sends_changed_and_a_refused_one_does_not() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let mut events = server.events();
    assert_eq!(
        server.send("DELETE", &server.api("/tasks/1"), &[]).status,
        403
    );
    assert_eq!(server.delete_as_page(99).status, 404);
    assert!(
        !events.try_wait_for("event: changed", Duration::from_millis(300)),
        "{}",
        events.received
    );
    let archive = server.send_json(
        "POST",
        &server.api("/tasks/1/archive"),
        "",
        Some(&server.token()),
    );
    assert_eq!(archive.status, 200, "{}", archive.body);
    assert_eq!(server.delete_as_page(1).status, 204);
    events.wait_for(
        "event: changed\ndata: {\"instanceId\":",
        Duration::from_secs(2),
    );
}

#[test]
fn a_keep_alive_comment_arrives_within_sixteen_seconds() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let mut events = server.events();
    events.wait_for("\n:", Duration::from_secs(17));
}

// ---------------------------------------------------------------- serve.json and startup

use remote_agent_project::paths::ServeInfo;

fn serve_json(home: &Path) -> Option<ServeInfo> {
    let text = std::fs::read_to_string(home.join("serve.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_serve_json(home: &Path, info: &ServeInfo) {
    std::fs::write(
        home.join("serve.json"),
        serde_json::to_string(info).unwrap(),
    )
    .unwrap();
}

/// A port nothing listens on.
fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// A stand-in for another server that answers `GET /api/health` with `pid`.
fn fake_health_server(pid: u32) -> (u16, JoinHandle<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            // Read the whole request first, or closing with unread data resets
            // the connection before the client sees the response.
            let mut request = Vec::new();
            let mut buf = [0u8; 512];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buf[..n]),
                }
            }
            let body = format!("{{\"ok\":true,\"pid\":{pid}}}");
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (port, handle)
}

fn info(pid: u32, port: u16) -> ServeInfo {
    ServeInfo {
        pid,
        port,
        started_at: "2026-10-02T01:00:00Z".into(),
        mode: Default::default(),
        idle_timeout_seconds: None,
    }
}

#[test]
fn serve_json_is_written_while_running_and_removed_when_the_server_stops() {
    let home = board_home();
    assert_eq!(serve_json(home.path()), None);
    let server = Running::start(home.path(), 0).unwrap();
    let written = serve_json(home.path()).expect("serve.json is written before ready");
    assert_eq!(written.pid, std::process::id());
    assert_eq!(written.port, server.port());
    assert!(
        remote_agent_project::clock::parse_utc(&written.started_at).is_ok(),
        "{}",
        written.started_at
    );
    server.stop().unwrap();
    assert_eq!(serve_json(home.path()), None);
    assert!(!home.path().join("serve.json").exists());
}

#[test]
fn serve_json_never_holds_the_session_token() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let text = std::fs::read_to_string(home.path().join("serve.json")).unwrap();
    assert!(!text.contains(&token));
}

#[test]
fn a_new_data_area_is_served_with_no_projects_and_unknown_projects_are_404() {
    let home = tempfile::tempdir().unwrap();
    let server = Running::start(home.path(), 0).unwrap();
    assert!(home.path().join("serve.json").exists());
    let ghost = ProjectId::generate().unwrap();
    let reply = server.get(&format!("/api/projects/{ghost}/summary"));
    assert_eq!(reply.status, 404);
    let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body["error"]["code"], "project_not_found");
    server.stop().unwrap();
    assert!(!home.path().join("serve.json").exists());
}

#[test]
fn a_second_server_for_the_same_data_directory_is_already_serving() {
    let home = board_home();
    let first = Running::start(home.path(), 0).unwrap();
    let before = serve_json(home.path());
    let error = Running::start(home.path(), 0).err().unwrap();
    assert_eq!(
        error,
        CliError::AlreadyServing {
            port: first.port(),
            auto: false
        }
    );
    // The first server is untouched.
    assert_eq!(serve_json(home.path()), before);
    assert_eq!(first.get("/api/health").status, 200);
    // Asking for the running server's own port is also "already serving".
    let error = Running::start(home.path(), first.port()).err().unwrap();
    assert_eq!(
        error,
        CliError::AlreadyServing {
            port: first.port(),
            auto: false
        }
    );
    first.stop().unwrap();
}

#[test]
fn a_port_in_use_by_something_else_is_port_in_use() {
    let home = board_home();
    let blocker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = blocker.local_addr().unwrap().port();
    let error = Running::start(home.path(), port).err().unwrap();
    assert_eq!(
        error,
        CliError::PortInUse {
            port,
            holder: remote_agent_project::error::PortHolder::OtherProgram
        }
    );
    assert_eq!(error.code(), "port_in_use");
    assert!(!home.path().join("serve.json").exists());
}

#[test]
fn a_serve_json_whose_server_is_gone_is_overwritten() {
    let home = board_home();
    write_serve_json(home.path(), &info(4_000_000, free_port()));
    let server = Running::start(home.path(), 0).unwrap();
    let written = serve_json(home.path()).unwrap();
    assert_eq!(written.pid, std::process::id());
    assert_eq!(written.port, server.port());
}

#[test]
fn a_serve_json_whose_health_reports_another_pid_is_overwritten() {
    let home = board_home();
    let (port, fake) = fake_health_server(1);
    write_serve_json(home.path(), &info(2, port));
    let server = Running::start(home.path(), 0).unwrap();
    assert_eq!(serve_json(home.path()).unwrap().port, server.port());
    fake.join().unwrap();
}

#[test]
fn a_serve_json_whose_port_answers_with_the_same_pid_means_already_serving() {
    let home = board_home();
    let (port, fake) = fake_health_server(2);
    write_serve_json(home.path(), &info(2, port));
    let error = Running::start(home.path(), 0).err().unwrap();
    assert_eq!(error, CliError::AlreadyServing { port, auto: false });
    fake.join().unwrap();
}

#[test]
fn a_broken_serve_json_is_overwritten() {
    let home = board_home();
    std::fs::write(home.path().join("serve.json"), "not json").unwrap();
    let server = Running::start(home.path(), 0).unwrap();
    assert_eq!(serve_json(home.path()).unwrap().port, server.port());
}

#[test]
fn stopping_leaves_a_serve_json_that_another_process_took_over() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    write_serve_json(home.path(), &info(1, 1));
    server.stop().unwrap();
    assert_eq!(serve_json(home.path()), Some(info(1, 1)));
}

// ---------------------------------------------------------------- CLI notification end to end

#[test]
fn notify_serve_from_the_cli_side_reaches_connected_browsers() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let mut events = server.events();
    store_in(home.path())
        .create_task(
            &main_id(home.path()),
            NewTask {
                title: "From the CLI side".into(),
                description: BODY.into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t(12),
        )
        .unwrap();
    let notified = with_home(
        home.path(),
        remote_agent_project::interact::notify::notify_serve,
    );
    assert!(notified);
    events.wait_for(
        "event: changed\ndata: {\"instanceId\":",
        Duration::from_secs(2),
    );
}

#[test]
fn notify_serve_is_false_after_the_server_stopped() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let port = server.port();
    server.stop().unwrap();
    // serve.json is gone, and a leftover one pointing at the closed port fails too.
    assert!(!with_home(
        home.path(),
        remote_agent_project::interact::notify::notify_serve
    ));
    write_serve_json(home.path(), &info(std::process::id(), port));
    assert!(!with_home(
        home.path(),
        remote_agent_project::interact::notify::notify_serve
    ));
}

// ---------------------------------------------------------------- serve command

use serve_process::ServeProcess;
use std::process::{Child, Stdio};

/// Start `rap serve` with `args`, serving the data area in `home`.
fn spawn_serve(home: &Path, args: &[&str]) -> ServeProcess {
    let child = Command::new(env!("CARGO_BIN_EXE_rap"))
        .env("RAP_AUTOSTART", "0")
        .env("RAP_OPEN_BROWSER", "0")
        .arg("serve")
        .args(args)
        .env("RAP_WATCH", "poll")
        .env("RAP_HOME", home)
        .env("TZ", "UTC")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    ServeProcess(child)
}

/// Wait for a complete serve.json. The server writes it in place, so the file
/// can exist before it can be read.
fn wait_for_serve_json(home: &Path, within: Duration) -> Option<ServeInfo> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Some(info) = serve_json(home) {
            return Some(info);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    serve_json(home)
}

fn wait_for_exit(child: &mut Child, within: Duration) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    child.try_wait().unwrap()
}

/// Start `rap serve` on a port the OS picks, check it serves, send `signal`,
/// and check it exits cleanly and removes serve.json.
fn serve_stops_on(signal: &str) {
    let home = board_home();
    let mut child = spawn_serve(home.path(), &["--port", "0"]);
    let serve_path = home.path().join("serve.json");
    let info = wait_for_serve_json(home.path(), Duration::from_secs(5))
        .expect("serve.json never appeared");
    assert_eq!(info.pid, child.id());
    let health = ureq::get(format!("http://127.0.0.1:{}/api/health", info.port))
        .call()
        .unwrap();
    assert_eq!(health.status().as_u16(), 200);

    let sent = Command::new("kill")
        .args([signal, &child.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    let status = wait_for_exit(&mut child, Duration::from_secs(5));
    assert_eq!(status.and_then(|s| s.code()), Some(0));
    assert!(!serve_path.exists(), "serve.json was left behind");
}

#[test]
#[cfg(unix)]
fn serve_stops_on_sigint_and_cleans_up() {
    serve_stops_on("-INT");
}

#[test]
#[cfg(unix)]
fn serve_stops_on_sigterm_and_cleans_up() {
    serve_stops_on("-TERM");
}

#[test]
fn serve_reports_an_unusable_shared_folder_with_exit_code_1() {
    let home = tempfile::tempdir().unwrap();
    // A file where the shared folder should be is not a folder of projects.
    std::fs::write(home.path().join("shared"), b"not a folder").unwrap();
    let mut child = spawn_serve(home.path(), &["--port", "0"]);
    let status = wait_for_exit(&mut child, Duration::from_secs(5)).expect("it should exit");
    assert_eq!(status.code(), Some(1));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(stderr.contains("Error: "), "{stderr}");
}

#[test]
fn serve_reports_a_port_in_use_with_exit_code_1() {
    let home = board_home();
    let blocker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = blocker.local_addr().unwrap().port();
    let mut child = spawn_serve(home.path(), &["--port", &port.to_string()]);
    let status = wait_for_exit(&mut child, Duration::from_secs(5)).expect("it should exit");
    assert_eq!(status.code(), Some(1));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(
        stderr.contains(&format!("Error: port {port} is already in use.")),
        "{stderr}"
    );
}

#[test]
fn serve_rejects_a_port_that_is_not_a_number() {
    let home = board_home();
    let mut child = spawn_serve(home.path(), &["--port", "not-a-port"]);
    let status = wait_for_exit(&mut child, Duration::from_secs(5)).expect("it should exit");
    assert_eq!(status.code(), Some(2));
    assert!(!home.path().join("serve.json").exists());
}

// ---------------------------------------------------------------- shared-file checks

/// Read `/summary` until `done` holds or three seconds pass. A save made outside
/// the server reaches the board after the watcher's short quiet period (AC-3).
fn summary_until(server: &Running, done: impl Fn(&serde_json::Value) -> bool) -> serde_json::Value {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let board: serde_json::Value =
            serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
        if done(&board) || Instant::now() > deadline {
            return board;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The error code of a JSON error body.
fn error_code_of(body: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(body).unwrap();
    value["error"]["code"].as_str().unwrap().to_string()
}

#[test]
fn a_task_md_with_a_missing_heading_is_reported_in_problems_until_it_is_fixed() {
    let home = board_home();
    let project = main_id(home.path());
    let server = Running::start(home.path(), 0).unwrap();
    let md = home
        .path()
        .join("shared/projects")
        .join(project.as_str())
        .join("tasks/1/TASK.md");
    let label = format!("projects/{project}/tasks/1/TASK.md");
    // A condition has no `done` key: the file is still being written, or was edited by hand.
    let original = std::fs::read_to_string(&md).unwrap();
    let (_, history) = original.split_once("history:").unwrap();
    let defective = format!("---\nacceptance:\n  - id: AC-1\n    text: Done\nhistory:{history}");
    std::fs::write(&md, &defective).unwrap();

    let board = summary_until(&server, |b| !b["problems"].as_array().unwrap().is_empty());
    let problems = board["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0]["file"], label);
    assert_eq!(problems[0]["field"], "acceptance[0].done");
    assert!(!problems[0]["reason"].as_str().unwrap().is_empty());
    // The task is still listed and flags the unreadable conditions; its detail still shows the
    // body as it was saved. The product does not rewrite the file.
    let task = board["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == 1)
        .unwrap();
    assert_eq!(task["acceptanceError"], true);
    let detail = server.get(&server.api("/tasks/1/detail?sections=document"));
    assert_eq!(detail.status, 200, "{}", detail.body);
    assert_eq!(detail_lines::document(&detail.body), "Some details\n");
    assert_eq!(std::fs::read_to_string(&md).unwrap(), defective);

    let parsed = remote_agent_project::file_store::history::parse_task(
        &original,
        remote_agent_project::file_store::history::ParseMode::Stored,
    );
    let input = remote_agent_project::file_store::history::parse_task(
        BODY,
        remote_agent_project::file_store::history::ParseMode::NewInput,
    );
    let fixed = remote_agent_project::file_store::history::compose_task(
        BODY,
        &input.body,
        Some(&input.acceptance),
        &parsed.history,
    )
    .unwrap();
    std::fs::write(&md, fixed).unwrap();
    let board = summary_until(&server, |b| b["problems"].as_array().unwrap().is_empty());
    assert!(board["problems"].as_array().unwrap().is_empty(), "{board}");
}

#[test]
fn the_summary_lists_each_epic_and_its_detail_has_the_document() {
    use remote_agent_project::file_store::model::NewEpic;
    let home = board_home();
    let project = main_id(home.path());
    store_in(home.path())
        .create_epic(
            &project,
            NewEpic {
                id: "epic-1".into(),
                name: "First epic".into(),
                color: Some("#3366cc".into()),
                draft: None,
                document: None,
            },
            t(12),
        )
        .unwrap();
    let server = Running::start(home.path(), 0).unwrap();
    let board = summary_until(&server, |b| !b["epics"].as_array().unwrap().is_empty());
    let epics = board["epics"].as_array().unwrap();
    // The two default epics come first in ID order, then the one added here.
    let ids: Vec<&str> = epics.iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["BUG", "ENHANCEMENT", "EPIC-1"], "{board}");
    let epic = &epics[2];
    assert_eq!(epic["id"], "EPIC-1");
    assert_eq!(epic["name"], "First epic");
    assert_eq!(epic["color"], "#3366CC");
    assert_eq!(epic["draft"], serde_json::Value::Null);
    assert_eq!(epic["waves"], serde_json::json!([]));
    assert_eq!(epic["wavesError"], false);
    let mut keys: Vec<&str> = epic
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "color",
            "detailVersions",
            "draft",
            "id",
            "name",
            "progress",
            "waves",
            "wavesError"
        ]
    );
    // The document and the attachments are read from the epic's detail.
    let detail = server.get(&server.api("/epics/EPIC-1/detail"));
    assert_eq!(detail.status, 200, "{}", detail.body);
    assert_eq!(
        detail_lines::document(&detail.body),
        remote_agent_project::file_store::validate::document_template()
    );
    let attachments = detail_lines::lines(&detail.body)
        .into_iter()
        .find(|event| event["type"] == "attachments")
        .expect("the attachments event");
    assert_eq!(attachments["items"], serde_json::json!([]));
}

#[test]
fn a_restarted_server_serves_the_same_tasks_and_version() {
    let home = board_home();
    let first = Running::start(home.path(), 0).unwrap();
    let before: serde_json::Value =
        serde_json::from_str(&first.get(&first.api("/summary")).body).unwrap();
    first.stop().unwrap();
    assert!(!home.path().join("serve.json").exists());

    let second = Running::start(home.path(), 0).unwrap();
    let after: serde_json::Value =
        serde_json::from_str(&second.get(&second.api("/summary")).body).unwrap();
    assert_eq!(after["version"], before["version"]);
    assert_eq!(after["tasks"], before["tasks"]);
    assert_eq!(after["tasks"].as_array().unwrap().len(), 3);
}

#[test]
fn archive_done_refuses_empty_and_repeated_lists_and_changed_targets_and_resends_are_idempotent() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let token = server.token();
    let bulk = |body: &str| {
        server.send_json(
            "POST",
            &server.api("/tasks/archive-done"),
            body,
            Some(&token),
        )
    };

    let empty = bulk(r#"{"ids":[]}"#);
    assert_eq!(empty.status, 422, "{}", empty.body);
    assert_eq!(error_code_of(&empty.body), "invalid_value");
    let repeated = bulk(r#"{"ids":[1,1]}"#);
    assert_eq!(repeated.status, 422, "{}", repeated.body);
    assert_eq!(error_code_of(&repeated.body), "invalid_value");

    // Task 1 is in Todo, so it is not a target: nothing is archived.
    let not_done = bulk(r#"{"ids":[1]}"#);
    assert_eq!(not_done.status, 409, "{}", not_done.body);
    assert_eq!(error_code_of(&not_done.body), "archive_targets_changed");
    let board: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
    assert_eq!(board["tasks"].as_array().unwrap().len(), 3);

    let moved = server.send_json(
        "POST",
        &server.api("/tasks/1/move"),
        r#"{"taskStatus":"done","reason":"Finish"}"#,
        Some(&token),
    );
    assert_eq!(moved.status, 200, "{}", moved.body);
    // A target that does not exist is a changed target too, and the others stay as they were.
    let missing = bulk(r#"{"ids":[1,99]}"#);
    assert_eq!(missing.status, 409, "{}", missing.body);
    assert_eq!(error_code_of(&missing.body), "archive_targets_changed");
    let archive: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/archive")).body).unwrap();
    assert!(archive["tasks"].as_array().unwrap().is_empty());

    let done = bulk(r#"{"ids":[1]}"#);
    assert_eq!(done.status, 200, "{}", done.body);
    let body: serde_json::Value = serde_json::from_str(&done.body).unwrap();
    assert_eq!(body["archivedCount"], 1);
    assert!(body["tasks"][0]["archivedAt"].is_string());

    // A resend of the same bulk archive archives nothing and answers the same tasks.
    let again = bulk(r#"{"ids":[1]}"#);
    assert_eq!(again.status, 200, "{}", again.body);
    let body: serde_json::Value = serde_json::from_str(&again.body).unwrap();
    assert_eq!(body["archivedCount"], 0);
    assert!(body["tasks"][0]["archivedAt"].is_string());
}

fn two_choices() -> Vec<remote_agent_project::file_store::model::Choice> {
    vec![
        remote_agent_project::file_store::model::Choice {
            id: "a".into(),
            label: "Plan A".into(),
        },
        remote_agent_project::file_store::model::Choice {
            id: "b".into(),
            label: "Plan B".into(),
        },
    ]
}

#[test]
fn a_write_with_a_token_from_an_earlier_server_asks_for_a_reload() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let body = r#"{"title":"Stale","description":"","assignee":"ai","actor":"ai"}"#;
    let stale = server.send_json(
        "POST",
        &server.api("/tasks"),
        body,
        Some("an-earlier-token"),
    );
    assert_eq!(stale.status, 403, "{}", stale.body);
    assert!(
        stale.body.contains("\"page_out_of_date\""),
        "{}",
        stale.body
    );
    let missing = server.send_json("POST", &server.api("/tasks"), body, None);
    assert_eq!(missing.status, 403, "{}", missing.body);
    assert!(missing.body.contains("\"forbidden\""), "{}", missing.body);
    let board: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
    assert!(
        board["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|task| task["title"] != "Stale")
    );
}

#[test]
fn the_summary_counts_each_epic_tasks_by_lane_with_archived_counted_once() {
    use remote_agent_project::file_store::model::NewEpic;
    use remote_agent_project::file_store::validate::EpicId;
    let home = board_home();
    let project = main_id(home.path());
    let store = store_in(home.path());
    for (id, name, minute) in [("epic-1", "Alpha", 12), ("epic-2", "Empty", 13)] {
        store
            .create_epic(
                &project,
                NewEpic {
                    id: id.into(),
                    name: name.into(),
                    color: Some("#3366cc".into()),
                    draft: None,
                    document: None,
                },
                t(minute),
            )
            .unwrap();
    }
    let alpha = EpicId::normalize("EPIC-1").unwrap();
    // Task 2 is Doing; task 3 is Doing too and is then archived, so it counts as archived only.
    store
        .set_task_epic(&project, 2, Some(&alpha), Actor::Ai, t(14))
        .unwrap();
    store
        .set_task_epic(&project, 3, Some(&alpha), Actor::Ai, t(15))
        .unwrap();
    store.archive_task(&project, 3, t(16)).unwrap();
    let server = Running::start(home.path(), 0).unwrap();

    let board: serde_json::Value =
        serde_json::from_str(&server.get(&server.api("/summary")).body).unwrap();
    let progress = |id: &str| {
        board["epics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|epic| epic["id"] == id)
            .unwrap_or_else(|| panic!("{id} is not in {board}"))["progress"]
            .clone()
    };
    assert_eq!(
        progress("EPIC-1"),
        serde_json::json!({"todo": 0, "doing": 1, "done": 0, "archived": 1, "total": 2}),
        "{board}"
    );
    assert_eq!(
        progress("EPIC-2"),
        serde_json::json!({"todo": 0, "doing": 0, "done": 0, "archived": 0, "total": 0}),
        "an epic with no tasks still has zeros"
    );
    // The summary's own task list keeps leaving archived tasks out.
    assert!(
        board["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|task| task["id"] != 3)
    );
}

/// Makes `count` more tasks on the main board and returns their IDs, oldest first.
fn add_tasks(home: &Path, count: usize) -> Vec<i64> {
    let store = store_in(home);
    let project = main_id(home);
    (0..count)
        .map(|i| {
            store
                .create_task(
                    &project,
                    NewTask {
                        title: format!("Bulk {i}"),
                        description: BODY.into(),
                        assignee: Assignee::Human,
                        actor: Actor::Human,
                        draft: None,
                    },
                    t(2),
                )
                .unwrap()
                .id
        })
        .collect()
}

fn archive_page(server: &Running, query: &str) -> serde_json::Value {
    let reply = server.get(&server.api(&format!("/archive{query}")));
    assert_eq!(reply.status, 200, "{}", reply.body);
    serde_json::from_str(&reply.body).unwrap()
}

fn page_ids(page: &serde_json::Value) -> Vec<i64> {
    page["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task["id"].as_i64().unwrap())
        .collect()
}

/// Archives `ids` one minute apart, in the order given, starting at `first`.
fn archive_in_order(home: &Path, ids: &[i64], first: DateTime<Utc>) {
    let store = store_in(home);
    let project = main_id(home);
    for (i, id) in ids.iter().enumerate() {
        let at = first + chrono::Duration::minutes(i as i64);
        store.archive_task(&project, *id, at).unwrap();
    }
}

#[test]
fn archive_api_pages_newest_first_by_keyset_with_the_total_and_a_final_null_cursor() {
    let home = board_home();
    let ids = add_tasks(home.path(), 57);
    // 60 tasks in all (3 from the board); archive them oldest-id-first, a minute apart.
    let all: Vec<i64> = [vec![1, 2, 3], ids].concat();
    archive_in_order(home.path(), &all, t(0));
    let server = Running::start(home.path(), 0).unwrap();

    let mut seen = Vec::new();
    let mut cursor = String::new();
    let mut pages = 0;
    loop {
        let query = if cursor.is_empty() {
            "?limit=25".to_string()
        } else {
            format!("?limit=25&cursor={cursor}")
        };
        let page = archive_page(&server, &query);
        assert_eq!(page["total"], 60, "{page}");
        seen.extend(page_ids(&page));
        pages += 1;
        match page["nextCursor"].as_str() {
            Some(next) => cursor = next.to_string(),
            None => break,
        }
    }
    assert_eq!(pages, 3);
    let expected: Vec<i64> = (1..=60).rev().collect();
    assert_eq!(seen, expected);
}

#[test]
fn archive_api_breaks_equal_times_by_the_higher_id_across_a_page_boundary() {
    let home = board_home();
    let project = main_id(home.path());
    let store = store_in(home.path());
    for id in [1, 2, 3] {
        store.archive_task(&project, id, t(20)).unwrap();
    }
    let server = Running::start(home.path(), 0).unwrap();
    let first = archive_page(&server, "?limit=1");
    assert_eq!(page_ids(&first), vec![3]);
    let cursor = first["nextCursor"].as_str().unwrap();
    let second = archive_page(&server, &format!("?limit=1&cursor={cursor}"));
    assert_eq!(page_ids(&second), vec![2]);
    let cursor = second["nextCursor"].as_str().unwrap();
    let last = archive_page(&server, &format!("?limit=1&cursor={cursor}"));
    assert_eq!(page_ids(&last), vec![1]);
    assert!(last["nextCursor"].is_null());
}

#[test]
fn archive_api_cursor_survives_an_archive_and_a_restore_between_pages() {
    let home = board_home();
    let ids = add_tasks(home.path(), 7);
    let all: Vec<i64> = [vec![1, 2, 3], ids].concat();
    // 10 archived tasks; #10 is the newest.
    archive_in_order(home.path(), &all[..9], t(0));
    let server = Running::start(home.path(), 0).unwrap();
    let first = archive_page(&server, "?limit=4");
    assert_eq!(page_ids(&first), vec![9, 8, 7, 6]);
    let cursor = first["nextCursor"].as_str().unwrap().to_string();

    // Between the reads, #10 is archived (newest) and #8 (already read) is restored.
    let store = store_in(home.path());
    let project = main_id(home.path());
    store
        .archive_task(&project, 10, t(0) + chrono::Duration::minutes(30))
        .unwrap();
    store.restore_task(&project, 8, t(50)).unwrap();

    let second = archive_page(&server, &format!("?limit=4&cursor={cursor}"));
    // An offset would repeat #6 or skip #5; the keyset continues exactly after #6.
    assert_eq!(page_ids(&second), vec![5, 4, 3, 2]);
    let third = archive_page(
        &server,
        &format!("?limit=4&cursor={}", second["nextCursor"].as_str().unwrap()),
    );
    assert_eq!(page_ids(&third), vec![1]);
    assert!(third["nextCursor"].is_null());
}

#[test]
fn archive_api_returns_only_the_epics_of_the_rows_on_the_page() {
    use remote_agent_project::file_store::model::NewEpic;
    use remote_agent_project::file_store::validate::EpicId;
    let home = board_home();
    let project = main_id(home.path());
    let store = store_in(home.path());
    for (id, name) in [("epic-1", "Old epic"), ("epic-2", "New epic")] {
        store
            .create_epic(
                &project,
                NewEpic {
                    id: id.into(),
                    name: name.into(),
                    color: Some("#3366cc".into()),
                    draft: None,
                    document: None,
                },
                t(12),
            )
            .unwrap();
    }
    for (task, epic) in [(1, "EPIC-1"), (2, "EPIC-2")] {
        store
            .set_task_epic(
                &project,
                task,
                Some(&EpicId::normalize(epic).unwrap()),
                Actor::Ai,
                t(14),
            )
            .unwrap();
    }
    archive_in_order(home.path(), &[1, 2], t(20));
    let server = Running::start(home.path(), 0).unwrap();
    let first = archive_page(&server, "?limit=1");
    assert_eq!(page_ids(&first), vec![2]);
    let names: Vec<&str> = first["epics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|epic| epic["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["New epic"]);
    let cursor = first["nextCursor"].as_str().unwrap();
    let second = archive_page(&server, &format!("?limit=1&cursor={cursor}"));
    assert_eq!(second["epics"][0]["name"], "Old epic");
    assert_eq!(second["epics"].as_array().unwrap().len(), 1);
}

#[test]
fn archive_api_refuses_a_bad_limit_or_cursor() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    for query in [
        "?limit=0",
        "?limit=201",
        "?limit=abc",
        "?cursor=not-a-cursor",
        "?cursor=eDp5",
    ] {
        let reply = server.get(&server.api(&format!("/archive{query}")));
        assert_eq!(reply.status, 422, "{query}: {}", reply.body);
        assert_eq!(error_code_of(&reply.body), "invalid_value", "{query}");
    }
}

#[test]
fn archive_api_answers_an_empty_archive_with_no_next_cursor() {
    let home = board_home();
    let server = Running::start(home.path(), 0).unwrap();
    let page = archive_page(&server, "");
    assert!(page_ids(&page).is_empty());
    assert_eq!(page["total"], 0);
    assert!(page["nextCursor"].is_null());
}
