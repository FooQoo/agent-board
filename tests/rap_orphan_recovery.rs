//! After a server restart, a provider process that is still running is found again from the
//! pid and start-time fingerprint the scheduler recorded: it is stopped and its session is
//! resumed from the saved session id, a pid that no longer matches is never touched, and the
//! same card is never started twice. The provider is a stand-in `claude` script on `PATH`
//! that prints its init event and then sleeps, so this test lives in its own binary.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use remote_agent_project::rap::scheduler::process::{inspect, is_alive_as};
use remote_agent_project::rap::scheduler::{
    CliProviderAdapter, ProcessIdentity, Provider, RapRunner, SchedulerStore,
};
use remote_agent_project::rap::{NewWork, RapStore, WorkId, WorkKind};

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn starts(out: &Path) -> Vec<String> {
    fs::read_to_string(out.join("args.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn recorded(scheduler: &SchedulerStore) -> ProcessIdentity {
    let flight = scheduler.in_flight().unwrap();
    assert_eq!(flight.len(), 1);
    flight[0].process.clone().expect("a recorded process")
}

#[test]
fn an_orphan_is_stopped_and_resumed_and_a_foreign_pid_is_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    let out = root.path().join("out");
    let logs = root.path().join("logs");
    let ws = root.path().join("ws");
    for dir in [&bin, &out, &ws] {
        fs::create_dir(dir).unwrap();
    }
    let script = bin.join("claude");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s ' \"$@\" >> \"{out}/args.txt\"; echo >> \"{out}/args.txt\"\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"orphan-session\"}}'\n\
             exec sleep 120\n",
            out = out.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };

    let db = root.path().join("rap.db");
    let store = RapStore::open(&db).unwrap();
    let scheduler = SchedulerStore::new(store.clone());
    let work: WorkId = store
        .create_work(NewWork {
            project_id: "demo",
            workspace: &ws,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: "Long run",
            rank: 1,
        })
        .unwrap()
        .id;
    scheduler
        .configure_work(work, Provider::ClaudeCode, true)
        .unwrap();
    let later = 4_000_000_000;

    // The first server starts the provider, then dies without stopping it: the adapter and
    // its handle to the child are dropped, the child keeps running.
    let first_server = CliProviderAdapter::with_log_dir(&logs);
    let first_claim = RapRunner::new(&store, &scheduler, &first_server)
        .dispatch_work_now(work, 10, &[Provider::ClaudeCode])
        .unwrap()
        .expect("the work is dispatched");
    let first = recorded(&scheduler);
    assert_eq!(
        inspect(first.pid).unwrap().fingerprint,
        first.fingerprint,
        "the recorded fingerprint is the process's own"
    );
    assert!(first.fingerprint.starts_with(&format!("{}:", first.pid)));
    wait_for("the first init event", || {
        fs::read_to_string(logs.join(format!("attempt-{}.jsonl", first_claim.attempt_id.0)))
            .is_ok_and(|log| log.contains("orphan-session"))
    });
    drop(first_server);
    assert_eq!(starts(&out).len(), 1);

    // After the restart the old child is alive and holds the card: nothing starts twice.
    let second_server = CliProviderAdapter::with_log_dir(&logs);
    let runner = RapRunner::new(&store, &scheduler, &second_server);
    assert!(
        runner
            .dispatch_work_now(work, later, &[Provider::ClaudeCode])
            .unwrap()
            .is_none()
    );
    assert_eq!(starts(&out).len(), 1);

    // A pid whose fingerprint no longer matches is another process: it is never touched.
    let real = first.clone();
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute(
            "UPDATE scheduler_dispatches SET process_fingerprint = ?1",
            [format!("{}:another start time", real.pid)],
        )
        .unwrap();
    let report = runner.reconcile().unwrap();
    assert_eq!(report.confirmed_stopped, 1);
    assert!(
        is_alive_as(real.pid, &real.fingerprint),
        "a process that does not match its fingerprint is left running"
    );

    // The retry resumes the session whose id was saved from the log.
    let claim = runner
        .dispatch_work_now(work, later, &[Provider::ClaudeCode])
        .unwrap()
        .expect("the work is retried");
    assert_eq!(claim.native_id.as_deref(), Some("orphan-session"));
    wait_for("the second start", || starts(&out).len() == 2);
    assert!(
        starts(&out)[1].contains("--resume orphan-session"),
        "{:?}",
        starts(&out)
    );
    let second = recorded(&scheduler);
    assert_ne!(second.pid, first.pid);
    wait_for("the second init event", || {
        fs::read_to_string(logs.join(format!("attempt-{}.jsonl", claim.attempt_id.0)))
            .is_ok_and(|log| log.contains("orphan-session"))
    });

    // Another restart: this child matches its fingerprint, so it is stopped and resumed.
    drop(second_server);
    let third_server =
        CliProviderAdapter::with_log_dir(&logs).with_stop_grace(Duration::from_secs(5));
    let runner = RapRunner::new(&store, &scheduler, &third_server);
    assert_eq!(runner.reconcile().unwrap().confirmed_stopped, 1);
    assert!(
        !is_alive_as(second.pid, &second.fingerprint),
        "the orphan was stopped"
    );
    runner
        .dispatch_work_now(work, later * 2, &[Provider::ClaudeCode])
        .unwrap()
        .expect("the work is resumed again");
    wait_for("the third start", || starts(&out).len() == 3);
    assert!(starts(&out)[2].contains("--resume orphan-session"));

    // Clean up the children this test left running.
    let third = recorded(&scheduler);
    remote_agent_project::rap::scheduler::process::stop_group(
        third.pid,
        &third.fingerprint,
        Duration::from_secs(5),
    );
    remote_agent_project::rap::scheduler::process::stop_group(
        real.pid,
        &real.fingerprint,
        Duration::from_secs(5),
    );
}
