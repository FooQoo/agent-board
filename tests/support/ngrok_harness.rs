//! A mock-connector harness for the ngrok monitor connection: a real server on
//! loopback whose tunnel is opened by a connector that never touches the network.

#![allow(dead_code)]

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use remote_agent_project::error::CliError;
use remote_agent_project::file_store::watch::WatchMode;
use remote_agent_project::server::monitor_connection::contracts::PublicOrigin;
use remote_agent_project::server::monitor_connection::keychain::{TokenVault, VaultError};
use remote_agent_project::server::monitor_connection::lifecycle::{
    Connector, FailureCode, MonitorEnv, OpenFailure, OpenFuture, OpenRequest, OpenedTunnel, Secret,
};
use remote_agent_project::server::push_delivery::{Outcome, PushTransport, Request, SendFuture};
use remote_agent_project::server::{
    MonitorOptions, MonitorReady, ServeConfig, run_until_with_monitor_in,
};
use serde_json::{Value, json};

use super::support::server_thread;
use super::support::token;

pub const TOKEN: &str = "tok-SECRET-0123456789";
pub const PUBLIC: &str = "https://fake-abc.ngrok.app";

// ------------------------------------------------------------- the harness

pub struct Call {
    pub token: String,
    pub backend: String,
    pub domain: Option<String>,
}

#[derive(Default)]
pub struct MockConnector {
    pub calls: Mutex<Vec<Call>>,
    pub opens: AtomicUsize,
    pub fail: Mutex<bool>,
    /// When set, `open` waits for a message before it answers.
    pub hold: Mutex<Option<mpsc::Receiver<()>>>,
    /// The public origin the next tunnel reports; `PUBLIC` when unset.
    pub public: Mutex<Option<String>>,
}

impl Connector for MockConnector {
    fn open(&self, request: OpenRequest) -> OpenFuture {
        self.opens.fetch_add(1, Ordering::SeqCst);
        self.calls.lock().unwrap().push(Call {
            token: request.token.expose().to_string(),
            backend: request.backend.to_string(),
            domain: request.domain.clone(),
        });
        let fail = *self.fail.lock().unwrap();
        let hold = self.hold.lock().unwrap().take();
        let public = self
            .public
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| PUBLIC.to_string());
        Box::pin(async move {
            if let Some(rx) = hold {
                tokio::task::spawn_blocking(move || {
                    let _ = rx.recv_timeout(Duration::from_secs(20));
                })
                .await
                .unwrap();
            }
            if fail {
                return Err(OpenFailure {
                    code: FailureCode::ConnectFailed,
                });
            }
            Ok(OpenedTunnel {
                public: PublicOrigin::parse(&public).unwrap(),
                keep_alive: Box::new(()),
            })
        })
    }
}

pub struct Reply {
    pub status: u16,
    pub body: String,
    pub headers: ureq::http::HeaderMap,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers
            .get(name)
            .map(|v| v.to_str().unwrap_or_default().to_string())
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
}

pub fn request(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Reply {
    // A redirect is the answer, not something to follow: the bare origin must show a 308.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    let mut req = ureq::http::Request::builder()
        .method(method)
        .uri(format!("http://{addr}{path}"));
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let request = req.body(body.to_owned()).unwrap();
    // A refused request is answered before its body is read, so on macOS the
    // client can see the reset (an I/O error such as EINVAL) while it is still
    // sending. Ask again in that case, as tests/common does.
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
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = response.body_mut().read_to_string().unwrap_or_default();
    Reply {
        status,
        body,
        headers,
    }
}

pub struct Server {
    pub local: std::net::SocketAddr,
    pub token: String,
    pub mock: Arc<MockConnector>,
    /// What the fake push services were sent.
    pub push: Arc<RecordingPush>,
    pub ready: Option<MonitorReady>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    handle: Option<JoinHandle<Result<(), CliError>>>,
}

/// A keychain in memory: saved tokens, a switch to make it unusable, and a count
/// of reads so a test can show the keychain was left alone.
pub struct MockVault {
    saved: Mutex<Option<String>>,
    usable: bool,
    pub loads: AtomicUsize,
    /// When set, `load` waits (until a message, a dropped sender or 20 seconds)
    /// as the OS keychain does while it asks the user for permission.
    pub hold: Mutex<Option<mpsc::Receiver<()>>>,
    /// The second save fails, as a keychain that stops answering does; later ones go through.
    pub fail_second_save: std::sync::atomic::AtomicBool,
    saves: AtomicUsize,
    /// Run once, right after the first successful save.
    pub after_first_save: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl MockVault {
    pub fn new(saved: Option<&str>, usable: bool) -> Arc<Self> {
        Arc::new(Self {
            saved: Mutex::new(saved.map(str::to_owned)),
            usable,
            loads: AtomicUsize::new(0),
            hold: Mutex::new(None),
            fail_second_save: std::sync::atomic::AtomicBool::new(false),
            saves: AtomicUsize::new(0),
            after_first_save: Mutex::new(None),
        })
    }
    pub fn saved(&self) -> Option<String> {
        self.saved.lock().unwrap().clone()
    }
}

impl TokenVault for MockVault {
    fn available(&self) -> bool {
        self.usable
    }
    fn load(&self) -> Result<Option<Secret>, VaultError> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        // What the read finds is fixed before it waits, as a slow keychain answers with
        // what it held when the read began.
        let found = self.saved();
        let hold = self.hold.lock().unwrap().take();
        if let Some(rx) = hold {
            let _ = rx.recv_timeout(Duration::from_secs(20));
        }
        if !self.usable {
            return Err(VaultError::Unavailable);
        }
        Ok(found.map(Secret::new))
    }
    fn save(&self, token: &Secret) -> Result<(), VaultError> {
        if !self.usable {
            return Err(VaultError::Unavailable);
        }
        let n = self.saves.fetch_add(1, Ordering::SeqCst);
        if n == 1 && self.fail_second_save.load(Ordering::SeqCst) {
            return Err(VaultError::Failed);
        }
        *self.saved.lock().unwrap() = Some(token.expose().to_owned());
        if n == 0
            && let Some(hook) = self.after_first_save.lock().unwrap().take()
        {
            hook();
        }
        Ok(())
    }
    fn delete(&self) -> Result<(), VaultError> {
        if !self.usable {
            return Err(VaultError::Unavailable);
        }
        *self.saved.lock().unwrap() = None;
        Ok(())
    }
}

pub struct Opts {
    pub vault: Arc<MockVault>,
    pub env_token: bool,
    /// `AGPJ_NGROK_DOMAIN`.
    pub env_domain: Option<String>,
    pub explicit: bool,
    pub mock: Arc<MockConnector>,
    /// A connector to use instead of the mock one (the mock then records nothing).
    pub connector: Option<Arc<dyn Connector>>,
    /// Stands in for the push services: records each message and answers `Delivered`.
    pub push: Arc<RecordingPush>,
}

/// A push service that takes everything and keeps what it was sent.
#[derive(Default)]
pub struct RecordingPush {
    pub requests: Mutex<Vec<Request>>,
}

impl PushTransport for RecordingPush {
    fn send(&self, request: Request) -> SendFuture {
        self.requests.lock().unwrap().push(request);
        Box::pin(async { Outcome::Delivered })
    }
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            vault: MockVault::new(None, true),
            env_token: false,
            env_domain: None,
            explicit: false,
            mock: Arc::new(MockConnector::default()),
            connector: None,
            push: Arc::new(RecordingPush::default()),
        }
    }
}

impl Server {
    pub fn try_start(home: &Path, opts: Opts) -> Result<Self, CliError> {
        let data_dir = home.to_path_buf();
        let (tx, rx) = mpsc::channel();
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
        let monitor = MonitorOptions {
            env: MonitorEnv {
                token: opts.env_token.then(|| Secret::new(TOKEN)),
                domain: opts.env_domain.clone(),
            },
            explicit: opts.explicit,
            connector: opts.connector.clone().unwrap_or_else(|| opts.mock.clone()),
            vault: opts.vault.clone(),
            push_transport: opts.push.clone(),
        };
        let handle = std::thread::spawn(move || {
            run_until_with_monitor_in(
                &data_dir,
                WatchMode::Poll,
                ServeConfig { port: 0 },
                monitor,
                async move {
                    let _ = stop_rx.await;
                },
                move |local, ready| {
                    let _ = tx.send((local, ready));
                },
            )
        });
        let started = match server_thread::wait_ready(&rx, stop_tx, handle) {
            Ok(started) => started,
            Err(result) => return result.map(|()| unreachable!("server never became ready")),
        };
        let (local, ready) = started.ready;
        let page = request(local, "GET", "/", &[], "").body;
        Ok(Self {
            local,
            token: token(&page),
            mock: opts.mock,
            push: opts.push,
            ready,
            stop: Some(started.stop),
            handle: Some(started.handle),
        })
    }

    pub fn start(home: &Path, opts: Opts) -> Self {
        Self::try_start(home, opts).unwrap_or_else(|e| panic!("did not start: {e}"))
    }

    /// A write that passes the page guard.
    pub fn write(&self, method: &str, path: &str, body: &Value) -> Reply {
        let origin = format!("http://127.0.0.1:{}", self.local.port());
        request(
            self.local,
            method,
            path,
            &[
                ("Origin", &origin),
                ("Sec-Fetch-Site", "same-origin"),
                ("X-Agpj-Token", &self.token),
                ("Content-Type", "application/json"),
            ],
            &body.to_string(),
        )
    }

    pub fn get(&self) -> Value {
        let r = request(self.local, "GET", "/api/monitor-connections", &[], "");
        assert_eq!(r.status, 200, "{}", r.body);
        r.json()
    }

    /// Settings with a domain: a string to save, or an empty one to clear it.
    pub fn put_domain(&self, enabled: bool, revision: u64, domain: &str) -> Reply {
        self.write(
            "PUT",
            "/api/monitor-connections/settings/ngrok",
            &json!({"enabled": enabled, "revision": revision, "domain": domain}),
        )
    }

    pub fn put(&self, enabled: bool, revision: u64) -> Reply {
        self.write(
            "PUT",
            "/api/monitor-connections/settings/ngrok",
            &json!({"enabled": enabled, "revision": revision}),
        )
    }

    /// The passcode the PC shows for the running connection.
    pub fn passcode(&self) -> String {
        self.get()["passcode"]
            .as_str()
            .expect("a ready connection shows its passcode")
            .to_string()
    }

    pub fn start_ngrok(&self, body: Value) -> Reply {
        self.write(
            "POST",
            "/api/monitor-connections/transports/ngrok/start",
            &body,
        )
    }

    pub fn stop_ngrok(&self) -> Reply {
        self.write(
            "POST",
            "/api/monitor-connections/transports/ngrok/stop",
            &json!({}),
        )
    }

    pub fn wait_status(&self, want: &str) -> Value {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let v = self.get();
            if v["status"] == want {
                return v;
            }
            assert!(
                Instant::now() < end,
                "status stayed {} (wanted {want})",
                v["status"]
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            server_thread::finish(self.stop.take(), handle);
        }
    }
}

pub fn backend_addr(call: &Call) -> std::net::SocketAddr {
    call.backend
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .parse()
        .unwrap()
}

pub fn all_files_text(dir: &Path) -> String {
    let mut out = String::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.push_str(&all_files_text(&path));
        } else if let Ok(bytes) = std::fs::read(&path) {
            out.push_str(&String::from_utf8_lossy(&bytes));
        }
        out.push_str(&path.to_string_lossy());
    }
    out
}
