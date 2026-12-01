/// The program and arguments a child is started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderCommand {
    pub program: String,
    pub args: Vec<String>,
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::fs;

    use crate::runtime::scheduler::{
        AdapterError, Claim, LaunchHandle, LaunchRequest, ProbeState, ProcessIdentity, Provider,
        ProviderAdapter, RuntimeRunner, SchedulerStore, StoppedOutcome,
    };
    use crate::runtime::{
        BoardLane, ContractId, EvidenceKind, NewWork, RuntimeStore, SessionPhase, WorkKind,
        WorkPhase,
    };

    struct ScriptedClaudeAdapter {
        /// The phase and the saved session id of each launch.
        launches: RefCell<Vec<(SessionPhase, Option<String>)>>,
        next_handle: RefCell<LaunchHandle>,
        probes: RefCell<HashMap<i64, ProbeState>>,
    }

    impl ProviderAdapter for ScriptedClaudeAdapter {
        fn start_session(&self, request: &LaunchRequest) -> Result<LaunchHandle, AdapterError> {
            self.launches
                .borrow_mut()
                .push((request.claim.phase, request.claim.native_id.clone()));
            Ok(self.next_handle.borrow().clone())
        }

        fn probe_session(&self, claim: &Claim, _process: Option<&ProcessIdentity>) -> ProbeState {
            self.probes
                .borrow()
                .get(&claim.attempt_id.0)
                .cloned()
                .unwrap_or(ProbeState::Unknown)
        }
    }

    #[test]
    fn claude_code_runs_full_plan_handoff_qa_recovery_and_contract_completion() {
        let root = tempfile::tempdir().unwrap();
        let ws = root.path().join("repo");
        fs::create_dir(&ws).unwrap();
        let db = root.path().join(crate::brand::DB_FILE);
        let store = RuntimeStore::open(&db).unwrap();
        let scheduler = SchedulerStore::new(store.clone());

        let work = store
            .create_work(NewWork {
                project_id: "demo",
                workspace: &ws,
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "Claude integration",
                rank: 1,
            })
            .unwrap()
            .id;
        scheduler
            .configure_work(work, Provider::ClaudeCode, true)
            .unwrap();

        let adapter = ScriptedClaudeAdapter {
            launches: RefCell::new(Vec::new()),
            next_handle: RefCell::new(LaunchHandle {
                process: ProcessIdentity {
                    pid: 7001,
                    fingerprint: "cc-plan".into(),
                },
                native_id: Some("cc-sess-plan".into()),
            }),
            probes: RefCell::new(HashMap::new()),
        };
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);

        // 1. Planning.
        let plan_claim = runner
            .dispatch_next(10, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(adapter.launches.borrow()[0].0, SessionPhase::Planning);
        adapter.probes.borrow_mut().insert(
            plan_claim.attempt_id.0,
            ProbeState::Stopped {
                outcome: StoppedOutcome::PlanReady,
                plan_bytes: Some(b"# Claude Plan".to_vec()),
                native_id: None,
            },
        );
        runner.reconcile().unwrap();
        let rev_id = store.work(work).unwrap().current_revision_id.unwrap();
        let contract = store
            .approve_plan_revision(work, rev_id, "human", 15)
            .unwrap();

        // 2. Separate execution session.
        *adapter.next_handle.borrow_mut() = LaunchHandle {
            process: ProcessIdentity {
                pid: 7002,
                fingerprint: "cc-exec".into(),
            },
            native_id: Some("cc-sess-exec".into()),
        };
        let exec_claim = runner
            .dispatch_next(16, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_ne!(exec_claim.session_id, plan_claim.session_id);
        assert_eq!(adapter.launches.borrow()[1].0, SessionPhase::Execution);

        // 3. Question pause -> reopen DB (restart recovery) -> answer -> resume the session.
        let q = store
            .ask_question(work, exec_claim.session_id, "Proceed?", 17)
            .unwrap();
        scheduler
            .confirm_stopped(&exec_claim, StoppedOutcome::AwaitingInput)
            .unwrap();
        let reopened = RuntimeStore::open(&db).unwrap();
        let reopened_sched = SchedulerStore::new(reopened.clone());
        reopened.answer_question(q.id, "Yes", "human", 18).unwrap();
        reopened
            .deliver_answer(q.id, exec_claim.session_id, 19)
            .unwrap();

        let runner2 = RuntimeRunner::new(&reopened, &reopened_sched, &adapter);
        let resumed = runner2
            .dispatch_next(20, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(resumed.session_id, exec_claim.session_id);
        assert_eq!(resumed.epoch, 2);
        assert_eq!(adapter.launches.borrow()[2].0, SessionPhase::Execution);
        // Old attempt update is rejected.
        assert!(
            reopened_sched
                .confirm_stopped(&exec_claim, StoppedOutcome::Verify)
                .is_err()
        );

        // 4. Finish execution, record evidence for current contract, and complete.
        reopened_sched
            .confirm_stopped(&resumed, StoppedOutcome::Verify)
            .unwrap();
        assert_eq!(reopened.work(work).unwrap().phase, WorkPhase::Verifying);
        reopened
            .record_evidence(
                work,
                ContractId(contract.id.0),
                EvidenceKind::Verification,
                "tests passed",
                None,
                21,
            )
            .unwrap();
        reopened
            .record_evidence(
                work,
                ContractId(contract.id.0),
                EvidenceKind::FinalResult,
                "final",
                None,
                22,
            )
            .unwrap();
        assert_eq!(reopened.complete_work(work).unwrap().lane, BoardLane::Done);
    }
}
