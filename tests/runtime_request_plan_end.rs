//! The planning run of a request ends without a plan revision to approve: the work item is
//! complete, the workspace is released, and a failed run is retried like any other.

use std::cell::RefCell;
use std::fs;

use board_core::system::scheduler::{
    AdapterError, Claim, LaunchHandle, LaunchRequest, ProbeState, ProcessIdentity, Provider,
    ProviderAdapter, RuntimeRunner, SchedulerStore, StoppedOutcome,
};
use board_core::system::{
    store::BoardLane, store::NewWork, store::RuntimeStore, store::SessionPhase, store::WorkId,
    store::WorkKind, store::WorkPhase,
};

struct Stand {
    outcome: RefCell<StoppedOutcome>,
}

impl ProviderAdapter for Stand {
    fn start_session(
        &self,
        request: &LaunchRequest,
        _: board_core::system::scheduler::Spawned<'_>,
    ) -> Result<LaunchHandle, AdapterError> {
        assert_eq!(request.claim.phase, SessionPhase::Planning);
        Ok(LaunchHandle {
            process: ProcessIdentity {
                pid: 4242,
                fingerprint: "fp".into(),
            },
            native_id: None,
        })
    }

    fn probe_session(&self, _claim: &Claim, _process: Option<&ProcessIdentity>) -> ProbeState {
        ProbeState::Stopped {
            outcome: *self.outcome.borrow(),
            plan_bytes: None,
            native_id: None,
        }
    }
}

fn setup(root: &std::path::Path) -> (RuntimeStore, SchedulerStore, WorkId) {
    let store = RuntimeStore::open(&root.join("agboard.db")).unwrap();
    let scheduler = SchedulerStore::new(store.clone());
    let ws = root.join("ws");
    fs::create_dir(&ws).unwrap();
    let work = store
        .create_work(NewWork {
            project_id: "demo",
            workspace: &ws,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: "Plan request Q-1",
            rank: 0,
        })
        .unwrap()
        .id;
    scheduler
        .configure_work(work, Provider::ClaudeCode, true)
        .unwrap();
    store
        .link_request_run(work, "demo", "Q-1", "Plan it.", "")
        .unwrap();
    (store, scheduler, work)
}

#[test]
fn a_finished_planning_run_completes_without_a_plan_to_approve() {
    let root = tempfile::tempdir().unwrap();
    let (store, scheduler, work) = setup(root.path());
    let stand = Stand {
        outcome: RefCell::new(StoppedOutcome::Planned),
    };
    let runner = RuntimeRunner::new(&store, &scheduler, &stand);
    runner
        .dispatch_work_now(work, 10, &[Provider::ClaudeCode])
        .unwrap()
        .expect("dispatched");
    assert_eq!(runner.reconcile().unwrap().confirmed_stopped, 1);

    let item = store.work(work).unwrap();
    assert_eq!(item.lane, BoardLane::Done);
    assert_eq!(item.phase, WorkPhase::Completed);
    // The slot and the workspace are free again.
    assert!(scheduler.in_flight().unwrap().is_empty());
}

#[test]
fn a_failed_planning_run_goes_back_to_waiting_for_a_retry() {
    let root = tempfile::tempdir().unwrap();
    let (store, scheduler, work) = setup(root.path());
    let stand = Stand {
        outcome: RefCell::new(StoppedOutcome::Retry { now: 10 }),
    };
    let runner = RuntimeRunner::new(&store, &scheduler, &stand);
    runner
        .dispatch_work_now(work, 10, &[Provider::ClaudeCode])
        .unwrap()
        .expect("dispatched");
    runner.reconcile().unwrap();
    let item = store.work(work).unwrap();
    assert_eq!(item.lane, BoardLane::Backlog);
    assert_eq!(item.phase, WorkPhase::Requested);
}
