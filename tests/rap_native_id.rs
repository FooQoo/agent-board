//! A provider session id is saved however short the run, even one that ends before the
//! scheduler's first sweep sees it running. A stand-in `codex` script on `PATH` plays the
//! provider, so this test lives in its own binary and may set `PATH`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use remote_agent_project::rap::scheduler::{
    CliProviderAdapter, Provider, RapRunner, SchedulerStore,
};
use remote_agent_project::rap::{NewWork, RapStore, WorkKind};

#[test]
fn a_run_shorter_than_the_sweep_still_saves_its_session_id() {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    let ws = root.path().join("ws");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&ws).unwrap();
    let script = bin.join("codex");
    fs::write(
        &script,
        "#!/bin/sh\necho '{\"type\":\"thread.started\",\"thread_id\":\"thread-from-init\"}'\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };

    let store = RapStore::open(&root.path().join("rap.db")).unwrap();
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
    let runner = RapRunner::new(&store, &scheduler, &adapter);
    runner
        .dispatch_work_now(work, 10, &[Provider::Codex])
        .unwrap()
        .expect("the work is dispatched");

    // The child is gone before the first sweep, so the sweep never sees it running.
    std::thread::sleep(Duration::from_millis(800));
    let report = runner.reconcile().unwrap();
    assert_eq!(report.still_running, 0);
    assert_eq!(report.confirmed_stopped, 1);
    let sessions = store.sessions(work).unwrap();
    assert_eq!(sessions[0].native_id.as_deref(), Some("thread-from-init"));
}
