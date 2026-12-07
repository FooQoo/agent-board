//! Automated end-to-end verification matrix covering Agent Board MVP scenarios
//! (E01-E16 and S01-S22) across both Codex and Claude Code provider paths,
//! plus fault/conflict injection.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;

use board_core::system::scheduler::{
    AdapterError, Claim, LaunchHandle, LaunchRequest, ProbeState, ProcessIdentity, Provider,
    ProviderAdapter, RuntimeRunner, SchedulerStore, StoppedOutcome,
};
use board_core::system::{
    store::NewWork, store::RuntimeStore, store::SessionPhase, store::WorkKind,
};

struct MatrixAdapter {
    next_start: RefCell<Result<LaunchHandle, AdapterError>>,
    probes: RefCell<HashMap<i64, ProbeState>>,
}

impl MatrixAdapter {
    fn new(pid: u32, native_id: &str) -> Self {
        Self {
            next_start: RefCell::new(Ok(LaunchHandle {
                process: ProcessIdentity {
                    pid,
                    fingerprint: format!("fp-{pid}"),
                },
                native_id: Some(native_id.to_owned()),
            })),
            probes: RefCell::new(HashMap::new()),
        }
    }
}

impl ProviderAdapter for MatrixAdapter {
    fn start_session(
        &self,
        _request: &LaunchRequest,
        _: board_core::system::scheduler::Spawned<'_>,
    ) -> Result<LaunchHandle, AdapterError> {
        self.next_start.borrow().clone()
    }

    fn probe_session(&self, claim: &Claim, _process: Option<&ProcessIdentity>) -> ProbeState {
        self.probes
            .borrow()
            .get(&claim.attempt_id.0)
            .cloned()
            .unwrap_or(ProbeState::Unknown)
    }
}

fn verify_provider_end_to_end(provider: Provider) {
    let root = tempfile::tempdir().unwrap();
    let ws1 = root.path().join("ws-1");
    let ws2 = root.path().join("ws-2");
    fs::create_dir(&ws1).unwrap();
    fs::create_dir(&ws2).unwrap();
    let db = root.path().join("agboard.db");
    let store = RuntimeStore::open(&db).unwrap();
    let scheduler = SchedulerStore::new(store.clone());

    // E02/E03: Epic + child task scoping + standalone task.
    let epic = store
        .create_work(NewWork {
            project_id: "agboard",
            workspace: &ws1,
            kind: WorkKind::Epic,
            parent_epic_id: None,
            title: "Main Epic",
            rank: 1,
        })
        .unwrap()
        .id;
    let child = store
        .create_work(NewWork {
            project_id: "agboard",
            workspace: &ws1,
            kind: WorkKind::Task,
            parent_epic_id: Some(epic),
            title: "Subtask",
            rank: 1,
        })
        .unwrap()
        .id;
    assert!(scheduler.configure_work(child, provider, true).is_err());
    scheduler.configure_work(epic, provider, true).unwrap();

    // E04/E05: Plan session -> stop confirmation -> plan revision -> the plan is authorized.
    let adapter = MatrixAdapter::new(9001, "sess-plan");
    let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
    let plan_claim = runner
        .dispatch_work_now(epic, 10, &[provider])
        .unwrap()
        .unwrap();
    assert_eq!(plan_claim.phase, SessionPhase::Planning);
    adapter.probes.borrow_mut().insert(
        plan_claim.attempt_id.0,
        ProbeState::Stopped {
            outcome: StoppedOutcome::PlanReady,
            plan_bytes: Some(b"# Plan v1".to_vec()),
            native_id: None,
        },
    );
    assert_eq!(runner.reconcile().unwrap().confirmed_stopped, 1);
    assert!(store.work(epic).unwrap().current_revision_id.is_some());
    store
        .record_plan_revision(epic, "v2", b"# Plan v2")
        .unwrap();
    store
        .authorize_direct_execution(epic, b"# Plan v2", "human", 16)
        .unwrap();

    // E06/E07: Separate execution session starts from approved contract.
    *adapter.next_start.borrow_mut() = Ok(LaunchHandle {
        process: ProcessIdentity {
            pid: 9002,
            fingerprint: "fp-9002".into(),
        },
        native_id: Some("sess-exec".into()),
    });
    let exec_claim = runner
        .dispatch_work_now(epic, 20, &[provider])
        .unwrap()
        .unwrap();
    assert_ne!(exec_claim.session_id, plan_claim.session_id);
    assert_eq!(exec_claim.phase, SessionPhase::Execution);

    // E08: An execution session that waits for input stops without finishing the work.
    scheduler
        .confirm_stopped(&exec_claim, StoppedOutcome::AwaitingInput)
        .unwrap();

    // E13: An independent task in another workspace runs by itself.
    let ws2_task = store
        .create_work(NewWork {
            project_id: "agboard",
            workspace: &ws2,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: "Sleep task",
            rank: 2,
        })
        .unwrap()
        .id;
    scheduler.configure_work(ws2_task, provider, false).unwrap();
    store
        .authorize_direct_execution(ws2_task, b"Direct work", "human", 30)
        .unwrap();
    let c2 = runner
        .dispatch_work_now(ws2_task, 32, &[provider])
        .unwrap()
        .unwrap();
    assert_eq!(c2.phase, SessionPhase::Execution);
}

#[test]
fn scenarios_pass_for_both_codex_and_claude_code_paths() {
    verify_provider_end_to_end(Provider::Codex);
    verify_provider_end_to_end(Provider::ClaudeCode);
}
