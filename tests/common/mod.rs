//! Shared harness for the epic, request, and shared-file HTTP and CLI tests.
//!
//! Servers listen on port 0 in a temporary data area. The CLI is the real
//! `agboard` binary run against the same `AGBOARD_HOME`.

#![allow(dead_code)]

use std::net::SocketAddr;
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

// A test that also loads `support/mobile_monitor.rs` gets a second, identical copy of this
// module; each harness keeps its own so that either one can be used alone.
#[allow(clippy::duplicate_mod)]
#[path = "../support/server_thread.rs"]
mod server_thread;

use board_core::business::store::FileStore;
use board_core::business::store::watch::WatchMode;
use board_core::error::CliError;
use board_core::server::{ServeConfig, run_until_in};
use chrono::Utc;
use serde_json::Value;

/// A valid 1x1 PNG.
pub fn png() -> Vec<u8> {
    vec![
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240,
        31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ]
}

/// A TASK.md body that the file store accepts.
pub const BODY: &str = "## 作業内容\n\nDetails\n\n## 完了条件と確認結果\n\n- [ ] AC-1. Done\n  - 確認結果: 未確認\n  - 根拠: 未記入\n  - 調整役の確認: 未確認\n\n## 実行記録\n\n";

/// Run the `agboard` binary in `home` with no terminal on standard input.
/// Returns the exit code, standard output, and standard error.
pub fn run_cli(home: &Path, args: &[&str]) -> (i32, String, String) {
    run_cli_inner(home, args, None)
}

/// Run `agboard` as an explicitly connected test session.
pub fn run_cli_with_connection(home: &Path, secret: &str, args: &[&str]) -> (i32, String, String) {
    run_cli_inner(home, args, Some(secret))
}

fn run_cli_inner(
    home: &Path,
    args: &[&str],
    connection_secret: Option<&str>,
) -> (i32, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_agboard"));
    command
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env("TZ", "UTC")
        .env_remove("AGBOARD_CONNECTION_SECRET")
        .current_dir(home)
        .args(folder_args(home, args))
        .stdin(std::process::Stdio::null());
    if let Some(secret) = connection_secret {
        command.env("AGBOARD_CONNECTION_SECRET", secret);
    }
    let output = command.output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// Create a real external connection for a project's default agent and return its secret.
pub fn connect_default_agent(home: &Path, project_name: &str) -> String {
    try_connect_default_agent(home, project_name).expect("default agent")
}

/// Used by integration fixtures that run the same CLI before and after creating a card.
pub fn try_connect_default_agent(home: &Path, project_name: &str) -> Option<String> {
    let store = FileStore::open(&home.join("shared"));
    let project_id = store.project_by_name(project_name).ok()?.id;
    static CONNECTIONS: OnceLock<Mutex<std::collections::HashMap<String, String>>> =
        OnceLock::new();
    let key = format!("{}:{project_id}", home.display());
    let connections = CONNECTIONS.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    let mut connections = connections
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(secret) = connections.get(&key) {
        return Some(secret.clone());
    }

    let agent = store
        .list_agents(&project_id)
        .unwrap()
        .into_iter()
        .find(|agent| agent.archived_at.is_none() && agent.roles.execution)?;
    let now = Utc::now();
    let secret = store
        .open_board_connection(
            &project_id,
            &agent.id,
            "test-agent",
            &format!("test:{}:{}", project_id.as_str(), std::process::id()),
            now,
        )
        .unwrap()
        .secret;
    connections.insert(key, secret.clone());
    Some(secret)
}

pub fn fixture_project_arg<'a>(args: &[&'a str]) -> Option<&'a str> {
    args.windows(2)
        .find(|pair| pair[0] == "--project")
        .map(|pair| pair[1])
}

pub fn json_ok_connected_fixture(home: &Path, args: &[&str]) -> Value {
    let secret =
        fixture_project_arg(args).and_then(|project| try_connect_default_agent(home, project));
    let (code, out, err) = run_cli_inner(home, args, secret.as_deref());
    assert_eq!(code, 0, "{args:?} failed: {err}");
    serde_json::from_str(&out).unwrap_or_else(|_| panic!("not JSON: {out}"))
}

/// Run a command that must succeed and parse its JSON output.
pub fn json_ok(home: &Path, args: &[&str]) -> Value {
    let (code, out, err) = run_cli(home, args);
    assert_eq!(code, 0, "{args:?} failed: {err}");
    serde_json::from_str(&out).unwrap_or_else(|_| panic!("not JSON: {out}"))
}

/// Run a command that must fail and return its JSON error code.
pub fn json_error(home: &Path, args: &[&str]) -> (i32, String) {
    let (code, _out, err) = run_cli(home, &[&["--json"], args].concat());
    assert_ne!(code, 0, "{args:?} unexpectedly succeeded");
    let value: Value =
        serde_json::from_str(&err).unwrap_or_else(|_| panic!("stderr is not JSON: {err}"));
    (code, value["error"]["code"].as_str().unwrap().to_string())
}

/// A project named "Demo" with one task (#1, AI, Doing, idle).
pub fn demo_project(home: &Path) {
    let (code, _, err) = run_cli(home, &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = run_cli(
        home,
        &[
            "--project",
            "Demo",
            "add",
            "Implement sharing",
            "--desc=---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: true\n---\n",
            "--assignee",
            "ai",
            "--actor",
            "human",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let store = board_core::business::store::FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    store
        .move_work_task_for_user(
            &project,
            1,
            board_core::domain::Column::Doing,
            board_core::domain::ChangeContext {
                actor: board_core::domain::Actor::Human,
                reason: "Start.".into(),
            },
            chrono::Utc::now(),
        )
        .unwrap();
}

pub struct Reply {
    pub status: u16,
    pub body: String,
    pub bytes: Vec<u8>,
    pub headers: Vec<(String, String)>,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {:?}", self.body))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn code(&self) -> String {
        self.json()["error"]["code"].as_str().unwrap().to_string()
    }
}

/// A running `agboard serve` on port 0, stopped on drop.
pub struct Running {
    pub addr: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    handle: Option<JoinHandle<Result<(), CliError>>>,
}

impl Running {
    pub fn start(home: &Path) -> Running {
        // The data area is passed in, so servers start in parallel without
        // touching AGBOARD_HOME, and the poll watch starts without FSEvents.
        let data_dir = home.to_path_buf();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
        let handle = std::thread::spawn(move || {
            run_until_in(
                &data_dir,
                WatchMode::Poll,
                ServeConfig { port: 0 },
                async move {
                    let _ = stop_rx.await;
                },
                move |addr| {
                    let _ = ready_tx.send(addr);
                },
            )
        });
        match server_thread::wait_ready(&ready_rx, stop_tx, handle) {
            Ok(started) => Running {
                addr: started.ready,
                stop: Some(started.stop),
                handle: Some(started.handle),
            },
            Err(result) => panic!("server did not start: {result:?}"),
        }
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// The write token the board page carries.
    pub fn token(&self) -> String {
        let page = self.get("/").body;
        let marker = "name=\"agboard-token\" content=\"";
        let start = page.find(marker).expect("token meta tag") + marker.len();
        page[start..start + 64].to_string()
    }

    /// The headers the board page sends with a write.
    pub fn page_headers(&self, token: &str) -> Vec<(String, String)> {
        vec![
            ("Origin".into(), format!("http://127.0.0.1:{}", self.port())),
            ("Sec-Fetch-Site".into(), "same-origin".into()),
            ("X-Agboard-Token".into(), token.into()),
        ]
    }

    pub fn get(&self, path: &str) -> Reply {
        self.request("GET", path, None, &[], None)
    }

    /// A JSON write sent the way the board page sends it.
    pub fn write(&self, method: &str, path: &str, body: Option<&str>) -> Reply {
        let headers = self.page_headers(&self.token());
        self.request(method, path, body, &headers, Some("application/json"))
    }

    /// A multipart write sent the way the board page sends it.
    pub fn write_multipart(
        &self,
        method: &str,
        path: &str,
        body: Vec<u8>,
        boundary: &str,
    ) -> Reply {
        let headers = self.page_headers(&self.token());
        let content_type = format!("multipart/form-data; boundary={boundary}");
        self.request_bytes(method, path, body, &headers, Some(&content_type))
    }

    pub fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
        headers: &[(String, String)],
        content_type: Option<&str>,
    ) -> Reply {
        self.request_bytes(
            method,
            path,
            body.unwrap_or("").as_bytes().to_vec(),
            headers,
            content_type,
        )
    }

    pub fn request_bytes(
        &self,
        method: &str,
        path: &str,
        body: Vec<u8>,
        headers: &[(String, String)],
        content_type: Option<&str>,
    ) -> Reply {
        let mut builder = ureq::http::Request::builder()
            .method(method)
            .uri(format!("http://{}{path}", self.addr));
        if let Some(content_type) = content_type {
            builder = builder.header("Content-Type", content_type);
        }
        for (name, value) in headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .into();
        let request = builder.body(body).unwrap();
        // A refused write is answered before the body is read, so the client
        // can see a reset while it is still sending. Ask again in that case.
        let mut attempts = 0;
        let mut response = loop {
            match agent.run(request.clone()) {
                Ok(response) => break response,
                Err(ureq::Error::Io(error))
                    if attempts < 4
                        && matches!(
                            error.kind(),
                            std::io::ErrorKind::InvalidInput
                                | std::io::ErrorKind::BrokenPipe
                                | std::io::ErrorKind::ConnectionReset
                        ) =>
                {
                    attempts += 1;
                }
                Err(error) => panic!("{method} {path}: {error:?}"),
            }
        };
        let headers = response
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_string()))
            .collect();
        let bytes = response.body_mut().read_to_vec().unwrap_or_default();
        Reply {
            status: response.status().as_u16(),
            headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            bytes,
        }
    }

    /// The `user_note` events in the snapshot of the run log at `path` (a card's
    /// `…/tasks/{id}/run/log`, a plan's `…/messages/{id}/run/log`, or an epic's log).
    #[allow(dead_code)]
    pub fn logged_notes(&self, path: &str) -> Vec<Value> {
        let reply = self.get(path);
        assert_eq!(reply.status, 200, "{}", reply.body);
        let snapshot = reply
            .body
            .split("\n\n")
            .find(|block| block.starts_with("event: snapshot"))
            .and_then(|block| block.lines().find_map(|l| l.strip_prefix("data: ")))
            .unwrap_or_else(|| panic!("no snapshot in {}", reply.body));
        let snapshot: Value = serde_json::from_str(snapshot).unwrap();
        snapshot["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "user_note")
            .cloned()
            .collect()
    }

    /// Stop the server and wait for it.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            server_thread::finish(self.stop.take(), handle);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// A multipart body with text fields and file parts. Each file is `(field, filename, bytes)`.
pub fn multipart(
    boundary: &str,
    fields: &[(&str, &str)],
    files: &[(&str, &str, &[u8])],
) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, value) in fields {
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    for (name, filename, bytes) in files {
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        out.extend_from_slice(bytes);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    out
}

/// A request as the `message ask --questions-json` argument: one question with two choices.
pub fn decision_json(question: &str) -> String {
    serde_json::json!({"questions": [{
        "body": question,
        "choices": [
            {"id": "a", "label": "Plan A"},
            {"id": "b", "label": "Plan B"}
        ]
    }]})
    .to_string()
}

/// `project create` binds the folder it runs in, and one folder belongs to one
/// project. Every create in a test therefore gets a folder of its own under
/// the test's data area, unless the arguments name one.
fn folder_args(home: &std::path::Path, args: &[&str]) -> Vec<String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let mut out: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    if let Some(at) = args.windows(2).position(|w| w == ["project", "create"]) {
        let name = at + 2;
        if args.get(name).is_some_and(|n| !n.starts_with('-')) && !args.contains(&"--folder") {
            let dir = home
                .join("folders")
                .join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
            std::fs::create_dir_all(&dir).unwrap();
            out.splice(
                name + 1..name + 1,
                ["--folder".to_string(), dir.display().to_string()],
            );
        }
    }
    out
}

/// Replaces the acceptance conditions of a card through the same whole-text edit a person's save
/// makes, keeping its body.
pub fn set_acceptance(
    store: &FileStore,
    project: &board_core::domain::ProjectId,
    id: i64,
    items: &[board_core::business::store::frontmatter::AcceptanceItem],
    now: chrono::DateTime<Utc>,
) {
    let body = store.task(project, id).unwrap().body;
    let mut text = String::from("---\nacceptance:\n");
    for item in items {
        text.push_str(&format!(
            "  - id: {}\n    text: {}\n    done: {}\n",
            item.id,
            serde_json::to_string(&item.text).unwrap(),
            item.done
        ));
    }
    text.push_str("---\n");
    text.push_str(&body);
    store
        .edit_task(project, id, None, Some(&text), now)
        .unwrap();
}
