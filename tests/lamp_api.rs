//! Lamp on the board server: the hook's events reach the board, the reads show it whole, the event
//! route takes only local JSON, and a restarted server reads the board back.
//!
//! Servers listen on port 0 in a temporary data directory.

#[path = "support/server_thread.rs"]
mod server_thread;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use board_core::business::store::watch::WatchMode;
use board_core::error::CliError;
use board_core::interact::notify::post_json;
use board_core::server::{ServeConfig, run_until_in};
use serde_json::Value;

struct Running {
    addr: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    handle: Option<JoinHandle<Result<(), CliError>>>,
}

impl Running {
    fn start(home: &Path) -> Running {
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

    fn port(&self) -> u16 {
        self.addr.port()
    }

    fn post(&self, body: &str) -> Option<u16> {
        post_json(
            self.port(),
            "/api/lamp/events",
            body,
            Duration::from_secs(5),
        )
    }

    /// A raw request: the status code and the body.
    fn raw(&self, request: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(self.addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut reply = String::new();
        let _ = stream.read_to_string(&mut reply);
        let status = reply
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let body = reply
            .split_once("\r\n\r\n")
            .map(|(_, b)| b.to_string())
            .unwrap_or_default();
        (status, body)
    }

    fn sessions(&self) -> Vec<Value> {
        let (status, body) = self.raw(&format!(
            "GET /api/lamp/sessions HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            self.port()
        ));
        assert_eq!(status, 200, "{body}");
        let shown: Value = serde_json::from_str(&body).unwrap();
        assert!(shown["now"].as_u64().is_some());
        shown["sessions"].as_array().unwrap().clone()
    }

    fn stop(mut self) {
        let _ = server_thread::finish(self.stop.take(), self.handle.take().unwrap());
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = server_thread::finish(self.stop.take(), handle);
        }
    }
}

const WORKING: &str = r#"{"source":"claude-code","session":"s1","project":"shop","title":"Fix the cart","state":"working","reason":"tool","detail":"Bash"}"#;

#[test]
fn an_event_from_this_pc_reaches_the_board() {
    let home = tempfile::tempdir().unwrap();
    let server = Running::start(home.path());
    assert!(server.sessions().is_empty());
    assert_eq!(server.post(WORKING), Some(204));
    let sessions = server.sessions();
    assert_eq!(sessions.len(), 1);
    let card = &sessions[0];
    assert_eq!(card["project"], "shop");
    assert_eq!(card["title"], "Fix the cart");
    assert_eq!(card["state"], "working");
    assert_eq!(card["detail"], "Bash");
    // A list of events is taken too; one unusable event makes the answer 400.
    let list = r#"[{"source":"codex","session":"s2","state":"waiting","reason":"reply"}]"#;
    assert_eq!(server.post(list), Some(204));
    assert_eq!(server.sessions().len(), 2);
    assert_eq!(server.post(r#"{"source":"x"}"#), Some(400));
    server.stop();
}

#[test]
fn the_event_route_takes_only_local_json() {
    let home = tempfile::tempdir().unwrap();
    let server = Running::start(home.path());
    let port = server.port();
    let send = |host: &str, kind: &str| {
        server
            .raw(&format!(
                "POST /api/lamp/events HTTP/1.1\r\nHost: {host}\r\n{kind}Content-Length: {}\r\nConnection: close\r\n\r\n{WORKING}",
                WORKING.len()
            ))
            .0
    };
    // A page elsewhere that points its own name at this PC is refused by the Host guard.
    assert_eq!(
        send("evil.example", "Content-Type: application/json\r\n"),
        403
    );
    // A form a page can send across sites without asking is not JSON.
    let local = format!("127.0.0.1:{port}");
    assert_eq!(send(&local, "Content-Type: text/plain\r\n"), 415);
    assert_eq!(send(&local, ""), 415);
    assert!(server.sessions().is_empty());
    assert_eq!(send(&local, "Content-Type: application/json\r\n"), 204);
    // Reading needs no token; writing anything else still does.
    let (status, _) = server.raw(&format!(
        "POST /api/lamp/sessions HTTP/1.1\r\nHost: {local}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    ));
    assert_ne!(status, 200);
    server.stop();
}

#[test]
fn the_stream_sends_the_board_and_then_each_change() {
    let home = tempfile::tempdir().unwrap();
    let server = Running::start(home.path());
    let mut stream = TcpStream::connect(server.addr).unwrap();
    write!(
        stream,
        "GET /api/lamp/stream HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: text/event-stream\r\n\r\n",
        server.port()
    )
    .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(50)))
        .unwrap();
    let mut received = String::new();
    let mut wait_for = |text: &str| {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut buf = [0u8; 4096];
        while !received.contains(text) && Instant::now() < deadline {
            if let Ok(n) = stream.read(&mut buf) {
                received.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        }
        received.contains(text)
    };
    assert!(wait_for(r#""sessions":[]"#));
    assert_eq!(server.post(WORKING), Some(204));
    assert!(wait_for("Fix the cart"));
    drop(stream);
    server.stop();
}

#[test]
fn the_hook_sends_what_an_agent_reports_and_nothing_private() {
    let home = tempfile::tempdir().unwrap();
    let server = Running::start(home.path());
    let payload = r#"{"hook_event_name":"PreToolUse","session_id":"chat","cwd":"/x/garden","tool_name":"Bash","tool_input":{"command":"SECRET"},"prompt":"SECRET"}"#;
    board_core::agent::lamp::run("claude", &mut payload.as_bytes(), home.path());
    let sessions = server.sessions();
    assert_eq!(sessions.len(), 1, "{sessions:?}");
    assert_eq!(sessions[0]["project"], "garden");
    assert_eq!(sessions[0]["source"], "claude-code");
    assert!(!serde_json::to_string(&sessions).unwrap().contains("SECRET"));
    // The end of the session takes the card away.
    let end = r#"{"hook_event_name":"SessionEnd","session_id":"chat","cwd":"/x/garden"}"#;
    board_core::agent::lamp::run("claude", &mut end.as_bytes(), home.path());
    assert!(server.sessions().is_empty());
    server.stop();
}

#[test]
fn the_hook_names_the_board_project_of_a_bound_folder_and_never_the_folder() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let store = board_core::business::store::FileStore::open(&home.path().join("shared"));
    let project = store.create_project("Garden", chrono::Utc::now()).unwrap();
    // Bindings are real paths, as `agboard project bind` saves them.
    let root = std::fs::canonicalize(work.path()).unwrap();
    store.bind_folder(&project.id, &root).unwrap();
    let inside = root.join("src");
    std::fs::create_dir_all(&inside).unwrap();
    let server = Running::start(home.path());
    let bound = serde_json::json!({
        "hook_event_name": "UserPromptSubmit", "session_id": "bound", "cwd": inside,
    });
    let loose =
        r#"{"hook_event_name":"UserPromptSubmit","session_id":"loose","cwd":"/x/elsewhere"}"#;
    board_core::agent::lamp::run("claude", &mut bound.to_string().as_bytes(), home.path());
    board_core::agent::lamp::run("claude", &mut loose.as_bytes(), home.path());
    let sessions = server.sessions();
    let of = |id: &str| {
        sessions
            .iter()
            .find(|s| s["session"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(of("bound")["boardProject"], project.id.to_string());
    assert_eq!(of("loose")["boardProject"], Value::Null);
    let sent = serde_json::to_string(&sessions).unwrap();
    assert!(!sent.contains(&root.display().to_string()), "{sent}");
    server.stop();
}

#[test]
fn a_restarted_server_reads_the_board_back() {
    let home = tempfile::tempdir().unwrap();
    let server = Running::start(home.path());
    assert_eq!(server.post(WORKING), Some(204));
    server.stop();
    assert!(home.path().join("lamp-board.json").exists());
    let server = Running::start(home.path());
    let sessions = server.sessions();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["title"], "Fix the cart");
    assert!(!home.path().join("lamp-board.json").exists());
    server.stop();
}
