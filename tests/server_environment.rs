//! Temporary-only regressions for server path capture and fixture environment isolation.

#[path = "support/mobile_monitor.rs"]
mod support;

use support::server_thread;

use std::ffi::OsString;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use remote_agent_project::file_store::{FileStore, layout, lock::WriteLock};
use remote_agent_project::lifecycle::LifecycleGuard;
use remote_agent_project::server::{ServeConfig, run_until};

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvironmentRestore(Option<OsString>);

impl EnvironmentRestore {
    fn capture() -> Self {
        Self(std::env::var_os("RAP_HOME"))
    }
}

impl Drop for EnvironmentRestore {
    fn drop(&mut self) {
        // SAFETY: every environment mutation in this test binary holds ENV_LOCK;
        // every server is stopped before its test releases the restoration guard.
        unsafe {
            match &self.0 {
                Some(value) => std::env::set_var("RAP_HOME", value),
                None => std::env::remove_var("RAP_HOME"),
            }
        }
    }
}

fn set_home(home: &std::path::Path) {
    // SAFETY: this deliberate startup race is serialized against other tests,
    // and both values point exclusively at temporary directories.
    unsafe { std::env::set_var("RAP_HOME", home) };
}

#[test]
fn server_startup_keeps_its_captured_directory_when_environment_changes() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let _restore = EnvironmentRestore::capture();
    let home = tempfile::tempdir().unwrap();
    let sentinel = tempfile::tempdir().unwrap();
    let marker = b"Temporary sentinel: no server may replace this file.";
    std::fs::write(sentinel.path().join("serve.json"), marker).unwrap();
    let shared = home.path().join("shared");
    let project = FileStore::open(&shared)
        .create_project("Blocked startup", chrono::Utc::now())
        .unwrap();
    // Startup reconciliation cannot reach serve.json until this temporary lock is released.
    let write_lock = WriteLock::acquire(&layout::write_lock(&layout::project_dir(
        &shared,
        &project.id,
    )))
    .unwrap();
    set_home(home.path());
    let (ready_tx, ready_rx) = mpsc::channel();
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
    let worker = std::thread::spawn(move || {
        run_until(
            ServeConfig { port: 0 },
            async move {
                let _ = stop_rx.await;
            },
            move |addr| {
                let _ = ready_tx.send(addr);
            },
        )
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while !home.path().join("lifecycle.lock").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    let captured_lifecycle = home.path().join("lifecycle.lock").exists();
    set_home(sentinel.path());
    drop(write_lock);
    let started = server_thread::wait_ready(&ready_rx, stop_tx, worker)
        .unwrap_or_else(|result| panic!("server did not start: {result:?}"));
    let captured_info = remote_agent_project::paths::read_serve_info_in(home.path());
    let sentinel_bytes = std::fs::read(sentinel.path().join("serve.json")).unwrap();
    server_thread::finish(Some(started.stop), started.handle)
        .expect("the server stops")
        .unwrap()
        .unwrap();
    assert!(
        captured_lifecycle,
        "startup must have selected the temporary home before changing the environment"
    );
    let addr = started.ready;
    assert_eq!(
        captured_info.map(|info| info.port),
        Some(addr.port()),
        "serve.json must use the same captured home as lifecycle/shared"
    );
    assert_eq!(
        sentinel_bytes, marker,
        "another temporary home's serve.json must remain untouched"
    );
    assert!(!sentinel.path().join("shared").exists());
    assert!(!sentinel.path().join("lifecycle.lock").exists());
    assert!(
        !home.path().join("serve.json").exists(),
        "shutdown removes only its captured registration"
    );
}

#[test]
fn monitor_fixture_restores_parent_environment_and_does_not_clear_it_at_shutdown() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let _restore = EnvironmentRestore::capture();
    let parent = tempfile::tempdir().unwrap();
    let next_parent = tempfile::tempdir().unwrap();
    let home = home();
    set_home(parent.path());
    let server = support::Running::start(home.path());
    let after_start = std::env::var_os("RAP_HOME");
    set_home(next_parent.path());
    drop(server);
    let after_shutdown = std::env::var_os("RAP_HOME");
    assert_eq!(after_start.as_deref(), Some(parent.path().as_os_str()));
    assert_eq!(
        after_shutdown.as_deref(),
        Some(next_parent.path().as_os_str())
    );
}

#[test]
fn failed_monitor_fixture_start_restores_parent_environment() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let _restore = EnvironmentRestore::capture();
    let parent = tempfile::tempdir().unwrap();
    let home = home();
    let _busy = LifecycleGuard::acquire(home.path()).unwrap();
    set_home(parent.path());
    let failed = std::panic::catch_unwind(|| support::Running::start(home.path()));
    let after_failure = std::env::var_os("RAP_HOME");
    assert!(
        failed.is_err(),
        "the temporary lifecycle lock must refuse startup"
    );
    assert_eq!(after_failure.as_deref(), Some(parent.path().as_os_str()));
    assert!(!parent.path().join("serve.json").exists());
}

/// A project with one AI card that already has an acceptance condition, so it may sit in Todo.
fn home() -> tempfile::TempDir {
    use remote_agent_project::domain::{Actor, Assignee, NewTask};
    use remote_agent_project::file_store::FileStore;
    let home = tempfile::tempdir().unwrap();
    let files = FileStore::open(&home.path().join("shared"));
    let id = files
        .create_project("monitor", chrono::Utc::now())
        .unwrap()
        .id;
    files
        .create_task(
            &id,
            NewTask {
                title: "Sample".into(),
                description: "---\nacceptance:\n  - id: AC-1\n    text: Verify\n    done: false\n---\n\n## 作業内容\n\nRead-only fixture\n".into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            chrono::Utc::now(),
        )
        .unwrap();
    home
}
