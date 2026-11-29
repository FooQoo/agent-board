//! A card resolves to the session of its active run, uniquely: its provider id, pid,
//! fingerprint, and dispatch state, optionally for one phase.

use std::fs;
use std::num::NonZeroU32;

use remote_agent_project::rap::scheduler::{
    AdapterError, Claim, LaunchHandle, LaunchRequest, ProbeState, ProcessIdentity, Provider,
    ProviderAdapter, RapRunner, SchedulerSettings, SchedulerStore,
};
use remote_agent_project::rap::{NewWork, RapError, RapStore, SessionPhase, WorkId, WorkKind};

struct Stand;

impl ProviderAdapter for Stand {
    fn start_session(&self, request: &LaunchRequest) -> Result<LaunchHandle, AdapterError> {
        let pid = 5000 + u32::try_from(request.claim.work_id.0).unwrap();
        Ok(LaunchHandle {
            process: ProcessIdentity {
                pid,
                fingerprint: format!("fp-{pid}"),
            },
            native_id: Some(format!("native-{pid}")),
        })
    }

    fn probe_session(&self, _claim: &Claim, _process: Option<&ProcessIdentity>) -> ProbeState {
        ProbeState::Unknown
    }
}

fn card_work(root: &std::path::Path, store: &RapStore, name: &str, task: i64) -> WorkId {
    let ws = root.join(name);
    fs::create_dir(&ws).unwrap();
    let work = store
        .create_work(NewWork {
            project_id: "demo",
            workspace: &ws,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: name,
            rank: 1,
        })
        .unwrap()
        .id;
    store.link_board_run(work, "demo", task).unwrap();
    work
}

#[test]
fn a_card_resolves_to_the_one_session_of_its_active_run() {
    let root = tempfile::tempdir().unwrap();
    let store = RapStore::open(&root.path().join("rap.db")).unwrap();
    let scheduler = SchedulerStore::new(store.clone());
    scheduler
        .set_settings(SchedulerSettings {
            max_sessions: NonZeroU32::new(3).unwrap(),
        })
        .unwrap();
    let first = card_work(root.path(), &store, "first", 7);
    scheduler
        .configure_work(first, Provider::Codex, true)
        .unwrap();

    // Queued work has no session yet.
    assert_eq!(store.board_run_session("demo", 7, None).unwrap(), None);

    let runner = RapRunner::new(&store, &scheduler, &Stand);
    runner
        .dispatch_work_now(first, 10, &[Provider::Codex])
        .unwrap()
        .expect("dispatched");
    let session = store
        .board_run_session("demo", 7, None)
        .unwrap()
        .expect("the active session");
    assert_eq!(session.work_id, first.0);
    assert_eq!(session.phase, "planning");
    assert_eq!(session.state, "running");
    assert_eq!(session.pid, Some(5000 + u32::try_from(first.0).unwrap()));
    assert_eq!(
        session.fingerprint.as_deref(),
        Some(format!("fp-{}", session.pid.unwrap()).as_str())
    );
    assert_eq!(
        session.native_id.as_deref(),
        Some(format!("native-{}", session.pid.unwrap()).as_str())
    );
    // The phase narrows the answer, and the run state carries the same session.
    assert!(
        store
            .board_run_session("demo", 7, Some(SessionPhase::Planning))
            .unwrap()
            .is_some()
    );
    assert_eq!(
        store
            .board_run_session("demo", 7, Some(SessionPhase::Execution))
            .unwrap(),
        None
    );
    assert_eq!(
        store.board_run_state("demo", 7).unwrap().session,
        Some(session)
    );
    // Another card does not resolve to it.
    assert_eq!(store.board_run_session("demo", 8, None).unwrap(), None);

    // Two active runs for one card break the invariant: reported, never guessed.
    let second = card_work(root.path(), &store, "second", 7);
    scheduler
        .configure_work(second, Provider::Codex, true)
        .unwrap();
    runner
        .dispatch_work_now(second, 11, &[Provider::Codex])
        .unwrap()
        .expect("dispatched");
    assert!(matches!(
        store.board_run_session("demo", 7, None),
        Err(RapError::Conflict(_))
    ));
}
