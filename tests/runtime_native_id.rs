//! A provider session id is saved however short the run, even one that ends before the
//! scheduler's first sweep sees it running. Our own Codex agent runs a fake `codex app-server`
//! (`tests/fixtures/fake_codex_app_server.py`), so this test lives in its own binary and may
//! set the environment.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use board_core::system::execution::CliProviderAdapter;
use board_core::system::scheduler::{Provider, RuntimeRunner, SchedulerStore};
use board_core::system::{store::NewWork, store::RuntimeStore, store::WorkKind};

#[test]
fn a_run_shorter_than_the_sweep_still_saves_its_session_id() {
    let root = tempfile::tempdir().unwrap();
    let ws = root.path().join("ws");
    std::fs::create_dir(&ws).unwrap();
    let fake =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_codex_app_server.py");
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe {
        std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard"));
        std::env::set_var("AGBOARD_CODEX_PATH", fake);
    }

    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    let scheduler = SchedulerStore::new(store.clone());
    let work = store
        .create_work(NewWork {
            project_id: "demo",
            workspace: &ws,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: "Short run",
            rank: 1,
        })
        .unwrap()
        .id;
    scheduler
        .configure_work(work, Provider::Codex, true)
        .unwrap();
    let adapter = CliProviderAdapter::with_log_dir(&root.path().join("logs"));
    let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
    runner
        .dispatch_work_now(work, 10, &[Provider::Codex])
        .unwrap()
        .expect("the work is dispatched");

    // The run ends by itself once its one turn is over; the sweep that sees it stopped saves
    // the session id the agent reported.
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let report = runner.reconcile().unwrap();
        if report.confirmed_stopped == 1 {
            break;
        }
        assert!(Instant::now() < deadline, "the run did not end");
        std::thread::sleep(Duration::from_millis(200));
    }
    let sessions = store.sessions(work).unwrap();
    assert_eq!(sessions[0].native_id.as_deref(), Some("T1"));
}
