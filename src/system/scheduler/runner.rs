use super::{Claim, ProcessIdentity, Provider, SchedulerStore, StoppedOutcome};
use crate::system::{
    store::ContractId, store::ContractKind, store::RuntimeError, store::RuntimeStore,
    store::SessionPhase,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchRequest {
    pub claim: Claim,
    pub contract_document: Option<Vec<u8>>,
    pub is_direct_execution: bool,
    /// The secret of the connection the board opened for this session, when the work item was
    /// started from a board task. It goes to the session's environment and nowhere else.
    pub connection_secret: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchHandle {
    pub process: ProcessIdentity,
    pub native_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    RateLimited { until: i64 },
    LaunchUncertain,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeState {
    Running {
        process: ProcessIdentity,
        native_id: Option<String>,
    },
    Stopped {
        outcome: StoppedOutcome,
        plan_bytes: Option<Vec<u8>>,
        /// The session id the provider reported before it stopped, so a run that ends
        /// between two sweeps still leaves its id behind for the next resume.
        native_id: Option<String>,
    },
    Unknown,
}

/// Called by [`ProviderAdapter::start_session`] as soon as the child process exists, before
/// anything slow such as the protocol handshake, so that the process is recorded durably while
/// the start is still going on. A server that crashes after this point finds the child again
/// from that record and stops it, instead of starting a second agent in the same workspace.
///
/// An error means the process could not be recorded: the adapter stops the child it just
/// started and fails the start with that error.
pub type Spawned<'a> = &'a dyn Fn(&ProcessIdentity) -> Result<(), AdapterError>;

pub trait ProviderAdapter {
    /// Start the session `request` asks for. An adapter that starts a process calls `spawned`
    /// with it as soon as it exists (see [`Spawned`]).
    fn start_session(
        &self,
        request: &LaunchRequest,
        spawned: Spawned<'_>,
    ) -> Result<LaunchHandle, AdapterError>;
    fn probe_session(&self, claim: &Claim, process: Option<&ProcessIdentity>) -> ProbeState;

    /// Allocate the connection a session started from the board works under, and return its
    /// secret. An adapter that opens none returns `None`.
    fn allocate_connection(&self, _claim: &Claim) -> Result<Option<String>, AdapterError> {
        Ok(None)
    }

    /// Release the connection [`allocate_connection`](Self::allocate_connection) gave this
    /// claim, if any. The runner calls it when the session could not be started; an adapter
    /// releases it itself when a started session ends.
    fn release_connection(&self, _claim: &Claim) {}

    /// Remove any log a run with the same attempt id left before this claim. Attempt ids are
    /// row ids, which the database can hand out again, and an attempt that fails before its
    /// session starts writes no log of its own: without this, the run log would show another
    /// run's output, such as the permission note of an old planning session, under this one.
    /// The runner calls it first, before any step of the launch can fail.
    fn discard_stale_log(&self, _claim: &Claim) {}
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReconcileReport {
    pub released_unstarted: usize,
    pub still_running: usize,
    pub confirmed_stopped: usize,
    pub marked_unknown: usize,
    /// Workspace reservations of planning runs that no dispatch holds any more.
    pub released_planning: usize,
    /// The work items whose stop was asked for and that no dispatch holds any more: a stopped
    /// process that left (this server's child or an orphan of the last one), or a reservation
    /// that never started. Each still has to be ended through `RuntimeHost::end_run`, which
    /// the worker does at once (see `system::cleanup`).
    pub stopped: Vec<crate::system::store::WorkId>,
    /// The dispatches whose reconciliation failed this pass. Each is logged and tried again on
    /// the next pass; the other dispatches are still reconciled.
    pub failed: usize,
}

/// Coordinates atomic claims, provider launches, and crash/event-loss recovery.
pub struct RuntimeRunner<'a> {
    store: &'a RuntimeStore,
    scheduler: &'a SchedulerStore,
    adapter: &'a dyn ProviderAdapter,
}

impl<'a> RuntimeRunner<'a> {
    pub fn new(
        store: &'a RuntimeStore,
        scheduler: &'a SchedulerStore,
        adapter: &'a dyn ProviderAdapter,
    ) -> Self {
        Self {
            store,
            scheduler,
            adapter,
        }
    }

    /// Manually dispatches one specific authorized work item that a person started.
    pub fn dispatch_work_now(
        &self,
        work_id: crate::system::store::WorkId,
        now: i64,
        available_providers: &[Provider],
    ) -> Result<Option<Claim>, RuntimeError> {
        let Some(claim) = self
            .scheduler
            .claim_work_now(work_id, now, available_providers)?
        else {
            return Ok(None);
        };
        self.launch_claimed(claim, now)
    }

    fn launch_claimed(&self, claim: Claim, now: i64) -> Result<Option<Claim>, RuntimeError> {
        self.adapter.discard_stale_log(&claim);
        let (contract_document, is_direct_execution) = match claim.phase {
            SessionPhase::Planning => (None, false),
            SessionPhase::Execution => {
                let contract_id = claim
                    .contract_id
                    .map(ContractId)
                    .ok_or(RuntimeError::Conflict("execution claim lacks contract"))?;
                let contract = self
                    .store
                    .current_contract(claim.work_id)?
                    .filter(|c| c.id == contract_id)
                    .ok_or(RuntimeError::Conflict(
                        "execution contract is no longer current",
                    ))?;
                let bytes = self
                    .store
                    .read_document(claim.work_id, &contract.document_hash)?;
                (Some(bytes), contract.kind == ContractKind::DirectExecution)
            }
        };

        if !self.scheduler.begin_launch(&claim)? {
            return Ok(None);
        }

        // The process is recorded the moment it exists, not after the start returns: the start
        // can take seconds, and a crash meanwhile must not leave a running child unrecorded.
        let record = |process: &ProcessIdentity| {
            self.scheduler
                .record_process(&claim, process, None)
                .map_err(|error| AdapterError::Failed(error.to_string()))
        };
        let started = self
            .adapter
            .allocate_connection(&claim)
            .and_then(|connection_secret| {
                self.adapter
                    .start_session(
                        &LaunchRequest {
                            claim: claim.clone(),
                            contract_document,
                            is_direct_execution,
                            connection_secret,
                        },
                        &record,
                    )
                    // A session that did not start gives its connection back, whichever step
                    // of the start failed. One that may have started keeps it until a probe
                    // finds out how it ended.
                    .inspect_err(|error| {
                        if *error != AdapterError::LaunchUncertain {
                            self.adapter.release_connection(&claim);
                        }
                    })
            });
        match started {
            Ok(handle) => {
                self.scheduler.record_process(
                    &claim,
                    &handle.process,
                    handle.native_id.as_deref(),
                )?;
                Ok(Some(claim))
            }
            Err(AdapterError::RateLimited { until }) => {
                self.scheduler
                    .confirm_stopped(&claim, StoppedOutcome::RateLimited { until })?;
                Ok(None)
            }
            Err(AdapterError::LaunchUncertain) => {
                self.scheduler.mark_unknown(&claim)?;
                Ok(None)
            }
            Err(AdapterError::Failed(reason)) => {
                eprintln!(
                    "scheduler: work {} could not start a session: {reason}",
                    claim.work_id.0
                );
                self.scheduler
                    .confirm_stopped(&claim, StoppedOutcome::Retry { now })?;
                Ok(None)
            }
        }
    }

    /// Reconciles every in-flight dispatch against the adapter to recover from
    /// crashes before/after launch and from missed exit events.
    pub fn reconcile(&self) -> Result<ReconcileReport, RuntimeError> {
        let mut report = ReconcileReport::default();
        for entry in self.scheduler.in_flight()? {
            // One dispatch that cannot be reconciled now does not hold up the others, nor the
            // stops the report carries: it is logged and tried again on the next pass.
            if let Err(error) = self.reconcile_one(&entry, &mut report) {
                eprintln!(
                    "scheduler: work {} could not be reconciled: {error}",
                    entry.claim.work_id.0
                );
                report.failed += 1;
            }
        }
        report.released_planning = self.scheduler.release_idle_planning()?;
        Ok(report)
    }

    /// Reconciles one in-flight dispatch (see [`Self::reconcile`]).
    fn reconcile_one(
        &self,
        entry: &crate::system::scheduler::InFlight,
        report: &mut ReconcileReport,
    ) -> Result<(), RuntimeError> {
        if !entry.started {
            self.scheduler.release_unstarted(&entry.claim)?;
            report.released_unstarted += 1;
            // A stop asked for before the start (or before a restart) is not undone by
            // putting the run back in the queue: it ends instead.
            if self.store.board_run_stop_requested(entry.claim.work_id)? {
                report.stopped.push(entry.claim.work_id);
            }
            return Ok(());
        }
        match self
            .adapter
            .probe_session(&entry.claim, entry.process.as_ref())
        {
            ProbeState::Running { process, native_id } => {
                self.scheduler
                    .record_process(&entry.claim, &process, native_id.as_deref())?;
                report.still_running += 1;
            }
            ProbeState::Stopped {
                outcome,
                plan_bytes,
                native_id,
            } => {
                if let Some(native_id) = native_id.as_deref() {
                    self.scheduler.record_native_id(&entry.claim, native_id)?;
                }
                self.scheduler.confirm_stopped(&entry.claim, outcome)?;
                if outcome == StoppedOutcome::Canceled {
                    report.stopped.push(entry.claim.work_id);
                }
                if outcome == StoppedOutcome::PlanReady
                    && let Some(bytes) = plan_bytes
                {
                    self.store.record_plan_revision(
                        entry.claim.work_id,
                        "captured plan revision",
                        &bytes,
                    )?;
                }
                report.confirmed_stopped += 1;
            }
            ProbeState::Unknown => {
                self.scheduler.mark_unknown(&entry.claim)?;
                report.marked_unknown += 1;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::fs;

    use super::*;
    use crate::system::{store::NewWork, store::WorkId, store::WorkKind, store::WorkPhase};

    struct FakeAdapter {
        launches: RefCell<Vec<LaunchRequest>>,
        next_start: RefCell<Result<LaunchHandle, AdapterError>>,
        probes: RefCell<HashMap<i64, ProbeState>>,
        released: RefCell<Vec<i64>>,
        /// Panic right after the process is reported, as a server that dies mid-start.
        crash_after_spawn: Cell<bool>,
        /// The process each probe was given.
        probed: RefCell<Vec<Option<ProcessIdentity>>>,
        /// The attempts whose stale log the runner discarded, in order.
        discarded: RefCell<Vec<i64>>,
    }

    impl FakeAdapter {
        fn new() -> Self {
            Self {
                launches: RefCell::new(Vec::new()),
                next_start: RefCell::new(Ok(LaunchHandle {
                    process: ProcessIdentity {
                        pid: 4000,
                        fingerprint: "fp-4000".into(),
                    },
                    native_id: Some("native-1".into()),
                })),
                probes: RefCell::new(HashMap::new()),
                released: RefCell::new(Vec::new()),
                crash_after_spawn: Cell::new(false),
                probed: RefCell::new(Vec::new()),
                discarded: RefCell::new(Vec::new()),
            }
        }
    }

    impl ProviderAdapter for FakeAdapter {
        fn start_session(
            &self,
            request: &LaunchRequest,
            spawned: Spawned<'_>,
        ) -> Result<LaunchHandle, AdapterError> {
            self.launches.borrow_mut().push(request.clone());
            let next = self.next_start.borrow().clone();
            if let Ok(handle) = &next {
                spawned(&handle.process)?;
                if self.crash_after_spawn.get() {
                    panic!("the server crashed while the session was starting");
                }
            }
            next
        }

        fn probe_session(&self, claim: &Claim, process: Option<&ProcessIdentity>) -> ProbeState {
            self.probed.borrow_mut().push(process.cloned());
            self.probes
                .borrow()
                .get(&claim.attempt_id.0)
                .cloned()
                .unwrap_or(ProbeState::Unknown)
        }

        fn release_connection(&self, claim: &Claim) {
            self.released.borrow_mut().push(claim.attempt_id.0);
        }

        fn discard_stale_log(&self, claim: &Claim) {
            self.discarded.borrow_mut().push(claim.attempt_id.0);
        }
    }

    fn setup() -> (tempfile::TempDir, RuntimeStore, SchedulerStore, WorkId) {
        let root = tempfile::tempdir().unwrap();
        let ws = root.path().join("ws");
        fs::create_dir(&ws).unwrap();
        let store = RuntimeStore::open(&root.path().join(crate::brand::DB_FILE)).unwrap();
        let scheduler = SchedulerStore::new(store.clone());
        let work = store
            .create_work(NewWork {
                project_id: "demo",
                workspace: &ws,
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "Build feature",
                rank: 1,
            })
            .unwrap()
            .id;
        (root, store, scheduler, work)
    }

    #[test]
    fn a_dispatch_that_cannot_be_reconciled_does_not_hold_up_the_others() {
        let (root, store, scheduler, first) = setup();
        let other_ws = root.path().join("ws2");
        fs::create_dir(&other_ws).unwrap();
        let second = store
            .create_work(NewWork {
                project_id: "demo",
                workspace: &other_ws,
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "Second",
                rank: 2,
            })
            .unwrap()
            .id;
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        let mut claims = Vec::new();
        for work in [first, second] {
            scheduler
                .configure_work(work, Provider::ClaudeCode, false)
                .unwrap();
            store
                .authorize_direct_execution(work, b"Brief", "human", 10)
                .unwrap();
            claims.push(
                runner
                    .dispatch_work_now(work, 11, &[Provider::ClaudeCode])
                    .unwrap()
                    .unwrap(),
            );
        }
        // The first reports an end its execution session cannot have; the second is unknown.
        adapter.probes.borrow_mut().insert(
            claims[0].attempt_id.0,
            ProbeState::Stopped {
                outcome: StoppedOutcome::PlanReady,
                plan_bytes: None,
                native_id: None,
            },
        );

        let report = runner.reconcile().unwrap();
        assert_eq!(report.failed, 1);
        assert_eq!(report.marked_unknown, 1);
    }

    #[test]
    fn a_waiting_runs_folder_that_went_away_does_not_hold_up_other_claims() {
        let (root, store, scheduler, first) = setup();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        scheduler
            .configure_work(first, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(first, b"Brief", "human", 10)
            .unwrap();
        let claim = runner
            .dispatch_work_now(first, 11, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        // The run waits for input: it keeps its folder reserved with no process. The folder
        // then goes away.
        scheduler
            .confirm_stopped(&claim, StoppedOutcome::AwaitingInput)
            .unwrap();
        fs::remove_dir_all(root.path().join("ws")).unwrap();

        let other_ws = root.path().join("ws2");
        fs::create_dir(&other_ws).unwrap();
        let second = store
            .create_work(NewWork {
                project_id: "demo",
                workspace: &other_ws,
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "Second",
                rank: 2,
            })
            .unwrap()
            .id;
        scheduler
            .configure_work(second, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(second, b"Brief", "human", 12)
            .unwrap();
        let claimed = runner
            .dispatch_work_now(second, 13, &[Provider::ClaudeCode])
            .unwrap();
        assert!(claimed.is_some(), "another folder's run starts");
    }

    #[test]
    fn the_session_id_of_a_stopped_run_is_saved_and_the_latest_id_wins() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::Codex, true)
            .unwrap();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        let claim = runner
            .dispatch_work_now(work, 10, &[Provider::Codex])
            .unwrap()
            .unwrap();
        assert_eq!(
            store.sessions(work).unwrap()[0].native_id.as_deref(),
            Some("native-1")
        );
        // A resume that yields a new id replaces the old one.
        scheduler.record_native_id(&claim, "native-2").unwrap();
        assert_eq!(
            store.sessions(work).unwrap()[0].native_id.as_deref(),
            Some("native-2")
        );
        // The run ends before any sweep saw it running: the stop carries the id.
        adapter.probes.borrow_mut().insert(
            claim.attempt_id.0,
            ProbeState::Stopped {
                outcome: StoppedOutcome::PlanReady,
                plan_bytes: Some(b"# Plan".to_vec()),
                native_id: Some("native-3".into()),
            },
        );
        assert_eq!(runner.reconcile().unwrap().confirmed_stopped, 1);
        assert_eq!(
            store.sessions(work).unwrap()[0].native_id.as_deref(),
            Some("native-3")
        );
    }

    #[test]
    fn hands_off_from_stopped_planning_session_to_separate_execution_session() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::Codex, true)
            .unwrap();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);

        // 1. Dispatch planning session.
        let plan_claim = runner
            .dispatch_work_now(work, 10, &[Provider::Codex])
            .unwrap()
            .unwrap();
        assert_eq!(plan_claim.phase, SessionPhase::Planning);

        // 2. Planning stops cleanly and produces plan text -> reconcile records revision.
        adapter.probes.borrow_mut().insert(
            plan_claim.attempt_id.0,
            ProbeState::Stopped {
                outcome: StoppedOutcome::PlanReady,
                plan_bytes: Some(b"# Approved Plan".to_vec()),
                native_id: None,
            },
        );
        let report = runner.reconcile().unwrap();
        assert_eq!(report.confirmed_stopped, 1);
        let item = store.work(work).unwrap();
        assert_eq!(item.phase, WorkPhase::AwaitingApproval);
        assert!(item.current_revision_id.is_some(), "plan revision recorded");

        // 3. The plan is authorized as the brief -> a separate execution session starts with it.
        store
            .authorize_direct_execution(work, b"# Approved Plan", "human", 20)
            .unwrap();
        *adapter.next_start.borrow_mut() = Ok(LaunchHandle {
            process: ProcessIdentity {
                pid: 4001,
                fingerprint: "fp-4001".into(),
            },
            native_id: Some("native-exec".into()),
        });
        let exec_claim = runner
            .dispatch_work_now(work, 21, &[Provider::Codex])
            .unwrap()
            .unwrap();
        assert_eq!(exec_claim.phase, SessionPhase::Execution);
        assert_ne!(exec_claim.session_id, plan_claim.session_id);
        let launches = adapter.launches.borrow();
        assert_eq!(
            launches[1].contract_document.as_deref(),
            Some(&b"# Approved Plan"[..])
        );
        assert!(launches[1].is_direct_execution);
    }

    /// The answer a run waited for arrived: its wait is over.
    fn answered(store: &RuntimeStore, work: WorkId) {
        store
            .write(|tx| {
                tx.execute(
                    "UPDATE scheduler_work SET waiting_reason = NULL, retry_at = NULL
                     WHERE work_id = ?1",
                    [work.0],
                )?;
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn a_card_run_stays_an_execution_session_through_a_failed_start_its_retry_and_a_resume() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(work, b"Release", "human", 10)
            .unwrap();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);

        // The first start fails before the session exists, as when the board is busy.
        *adapter.next_start.borrow_mut() = Err(AdapterError::Failed("the board is busy".into()));
        assert_eq!(
            runner
                .dispatch_work_now(work, 11, &[Provider::ClaudeCode])
                .unwrap(),
            None
        );
        assert_eq!(store.work(work).unwrap().phase, WorkPhase::Ready);

        // The retry starts an execution session again.
        *adapter.next_start.borrow_mut() = FakeAdapter::new().next_start.into_inner();
        let retried = runner
            .dispatch_work_now(work, 100, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(retried.phase, SessionPhase::Execution);

        // It waits for an answer, and the answer resumes the saved session as an execution one.
        scheduler
            .confirm_stopped(&retried, StoppedOutcome::AwaitingInput)
            .unwrap();
        answered(&store, work);
        let resumed = runner
            .dispatch_work_now(work, 200, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(resumed.phase, SessionPhase::Execution);
        assert_eq!(resumed.session_id, retried.session_id);
        assert_eq!(resumed.native_id.as_deref(), Some("native-1"));

        let launches = adapter.launches.borrow();
        assert!(
            launches
                .iter()
                .all(|launch| launch.claim.phase == SessionPhase::Execution)
        );
        // Every attempt, the one that failed to start too, began without another run's log.
        let attempts: Vec<i64> = launches.iter().map(|l| l.claim.attempt_id.0).collect();
        assert_eq!(*adapter.discarded.borrow(), attempts);
    }

    #[test]
    fn a_requests_planning_run_stays_a_planning_session_when_its_answer_resumes_it() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::ClaudeCode, true)
            .unwrap();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        let first = runner
            .dispatch_work_now(work, 10, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(first.phase, SessionPhase::Planning);
        scheduler
            .confirm_stopped(&first, StoppedOutcome::AwaitingInput)
            .unwrap();
        answered(&store, work);
        let resumed = runner
            .dispatch_work_now(work, 20, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(resumed.phase, SessionPhase::Planning);
        assert_eq!(resumed.session_id, first.session_id);
    }

    #[test]
    fn direct_execution_skips_planning_session() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(work, b"Direct brief", "human", 10)
            .unwrap();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);

        let claim = runner
            .dispatch_work_now(work, 11, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(claim.phase, SessionPhase::Execution);
        assert_eq!(store.sessions(work).unwrap().len(), 1);
        assert!(adapter.launches.borrow()[0].is_direct_execution);
    }

    #[test]
    fn recovers_from_pre_and_post_launch_crashes_rate_limits_and_missed_events() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(work, b"Recoverable task", "human", 10)
            .unwrap();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);

        // Crash before begin_launch (reserved) -> reconcile releases without double launch.
        let unstarted = scheduler
            .claim_next(11, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(runner.reconcile().unwrap().released_unstarted, 1);
        assert!(
            scheduler
                .confirm_stopped(&unstarted, StoppedOutcome::Verify)
                .is_err()
        );

        // Uncertain launch -> stays unknown and blocks second launch until probe confirms stopped.
        *adapter.next_start.borrow_mut() = Err(AdapterError::LaunchUncertain);
        assert_eq!(
            runner
                .dispatch_work_now(work, 12, &[Provider::ClaudeCode])
                .unwrap(),
            None
        );
        assert_eq!(scheduler.in_flight().unwrap().len(), 1);
        assert_eq!(
            runner
                .dispatch_work_now(work, 13, &[Provider::ClaudeCode])
                .unwrap(),
            None
        );
        let unknown_claim = scheduler.in_flight().unwrap()[0].claim.clone();
        assert_eq!(runner.reconcile().unwrap().marked_unknown, 1);

        // Probe now confirms missed exit -> recovers to verifying!
        adapter.probes.borrow_mut().insert(
            unknown_claim.attempt_id.0,
            ProbeState::Stopped {
                outcome: StoppedOutcome::Verify,
                plan_bytes: None,
                native_id: None,
            },
        );
        assert_eq!(runner.reconcile().unwrap().confirmed_stopped, 1);
        assert_eq!(store.work(work).unwrap().phase, WorkPhase::Verifying);

        // A rate-limited launch records its wait reason and blocks claims until the reset.
        let until = 1_795_834_800;

        let work2 = store
            .create_work(NewWork {
                project_id: "demo",
                workspace: &_root.path().join("ws"),
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "Rate limited task",
                rank: 2,
            })
            .unwrap()
            .id;
        scheduler
            .configure_work(work2, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(work2, b"brief 2", "human", 20)
            .unwrap();
        *adapter.next_start.borrow_mut() = Err(AdapterError::RateLimited { until });
        assert_eq!(
            runner
                .dispatch_work_now(work2, 21, &[Provider::ClaudeCode])
                .unwrap(),
            None
        );
        assert_eq!(
            scheduler.waiting_reason(work2).unwrap(),
            Some(("rate_limited".to_owned(), Some(until)))
        );
        // Blocked before reset time, allowed at reset time.
        *adapter.next_start.borrow_mut() = Ok(LaunchHandle {
            process: ProcessIdentity {
                pid: 4002,
                fingerprint: "fp-4002".into(),
            },
            native_id: Some("native-after-limit".into()),
        });
        assert_eq!(
            runner
                .dispatch_work_now(work2, until - 1, &[Provider::ClaudeCode])
                .unwrap(),
            None
        );
        let after = runner
            .dispatch_work_now(work2, until, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(after.work_id, work2);
    }

    #[test]
    fn a_session_that_did_not_start_gives_its_connection_back() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(work, b"brief", "human", 10)
            .unwrap();
        let adapter = FakeAdapter::new();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);

        // Whichever step of the start failed, the connection allocated for it is released.
        *adapter.next_start.borrow_mut() = Err(AdapterError::Failed("no log folder".into()));
        assert_eq!(
            runner
                .dispatch_work_now(work, 11, &[Provider::ClaudeCode])
                .unwrap(),
            None
        );
        assert_eq!(adapter.released.borrow().len(), 1);

        // A start that may have happened keeps its connection until a probe finds out.
        *adapter.next_start.borrow_mut() = Err(AdapterError::LaunchUncertain);
        assert_eq!(
            runner
                .dispatch_work_now(work, 200, &[Provider::ClaudeCode])
                .unwrap(),
            None
        );
        assert_eq!(adapter.released.borrow().len(), 1);
    }

    #[test]
    fn a_crash_while_the_session_starts_leaves_the_process_recorded() {
        let (_root, store, scheduler, work) = setup();
        scheduler
            .configure_work(work, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(work, b"brief", "human", 10)
            .unwrap();
        let adapter = FakeAdapter::new();
        adapter.crash_after_spawn.set(true);
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);

        // The child exists, but the server dies before the start returns.
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            runner.dispatch_work_now(work, 11, &[Provider::ClaudeCode])
        }));
        assert!(crashed.is_err());

        // After the restart the dispatch carries the child, so the probe can find and stop it
        // before a retry starts another agent in the same workspace.
        let in_flight = scheduler.in_flight().unwrap();
        assert_eq!(in_flight.len(), 1);
        assert!(in_flight[0].started);
        let child = ProcessIdentity {
            pid: 4000,
            fingerprint: "fp-4000".into(),
        };
        assert_eq!(in_flight[0].process.as_ref(), Some(&child));
        let restarted = FakeAdapter::new();
        RuntimeRunner::new(&store, &scheduler, &restarted)
            .reconcile()
            .unwrap();
        assert_eq!(*restarted.probed.borrow(), vec![Some(child)]);
    }
}
