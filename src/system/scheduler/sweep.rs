use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use super::queued::{dispatch_queued, refresh_waiting};
use super::{ExternalId, Provider, ProviderAdapter, RuntimeRunner, SchedulerStore, now_secs};
use crate::system::{store::RuntimeHost, store::WorkId};

impl SchedulerStore {
    /// The work items whose failed start is waiting for a retry that is now due: a card's run,
    /// or a planning run, such as a request's plan whose saved session could not be resumed. A
    /// work item that is exhausted, rate limited, finished, or stopped by a person is not listed.
    pub(super) fn due_retries(
        &self,
        now: i64,
    ) -> Result<Vec<WorkId>, crate::system::store::RuntimeError> {
        let sql = format!(
            "SELECT {} FROM work_items w JOIN scheduler_work sw ON sw.work_id = w.id
             WHERE sw.waiting_reason = 'retry_wait' AND sw.retry_at <= ?1
               AND (w.lane IN ('todo', 'doing')
                    OR (w.lane = 'backlog' AND w.phase = 'requested'
                        AND sw.planning_authorized = 1))",
            super::order::ORDER_COLUMNS
        );
        self.store
            .read(|connection| self.in_board_order(connection, &sql, [now]))
    }
}

/// Starts again the work items whose retry time has come, and reports failures to the server log.
fn dispatch_due_retries(
    scheduler: &SchedulerStore,
    runner: &RuntimeRunner<'_>,
    now: i64,
    providers: &[Provider],
) {
    match scheduler.due_retries(now) {
        Ok(due) => {
            for work_id in due {
                if let Err(error) = runner.dispatch_work_now(work_id, now, providers) {
                    eprintln!("scheduler: retrying work {} failed: {error}", work_id.0);
                }
            }
        }
        Err(error) => eprintln!("scheduler: listing retries failed: {error}"),
    }
}

/// The providers a work item may be started with now: the two built in, and the external
/// ones the registry holds at this moment (read again each round, so an edit of the file
/// needs no restart).
fn available_providers(shared: &std::path::Path) -> Vec<Provider> {
    let mut providers = vec![Provider::Codex, Provider::ClaudeCode];
    providers.extend(
        crate::system::providers::load_from(&crate::system::providers::path_near(shared))
            .providers
            .iter()
            .map(|p| Provider::External(ExternalId::new(&p.id))),
    );
    providers
}

/// Runs the background Agent Board scheduler loop inside `agboard serve`: each round reconciles
/// the in-flight attempts with `adapter`, then claims the work that may start now (a person's
/// start, a due retry, the queue) and hands each claim to `adapter` to start.
pub fn spawn_sweeps(
    runtime: Arc<RuntimeHost>,
    shared: std::path::PathBuf,
    adapter: Arc<dyn ProviderAdapter + Send + Sync>,
    mut shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            let rt = runtime.clone();
            let ad = adapter.clone();
            let shared = shared.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let providers = available_providers(&shared);
                let runner = RuntimeRunner::new(&rt.store, &rt.scheduler, ad.as_ref());
                match runner.reconcile() {
                    Ok(report) => rt.end_stopped_runs(
                        &crate::business::store::FileStore::open(&shared),
                        &report.stopped,
                    ),
                    Err(error) => eprintln!("scheduler: reconcile failed: {error}"),
                }
                refresh_waiting(&rt.scheduler, &shared);
                let now = now_secs();
                while let Some(work_id) = rt.take_manual_run() {
                    if let Err(error) = runner.dispatch_work_now(work_id, now, &providers) {
                        eprintln!("scheduler: starting work {} failed: {error}", work_id.0);
                    }
                }
                dispatch_due_retries(&rt.scheduler, &runner, now, &providers);
                dispatch_queued(&rt.scheduler, &runner, now, &providers);
                rt.announce_sweep();
            })
            .await;

            tokio::select! {
                _ = runtime.woken() => {}
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                _ = shutdown.changed() => {
                    if *shutdown.borrow() {
                        break;
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;

    use super::*;
    use crate::system::scheduler::runner::{
        AdapterError, LaunchHandle, LaunchRequest, ProbeState, ProviderAdapter,
    };
    use crate::system::scheduler::{Claim, ProcessIdentity};
    use crate::system::{store::NewWork, store::RuntimeStore, store::WorkKind};

    /// Fails every start until told to succeed, and counts the starts.
    struct Flaky {
        fail: Cell<bool>,
        starts: Cell<u32>,
    }

    impl Flaky {
        fn failing() -> Self {
            Self {
                fail: Cell::new(true),
                starts: Cell::new(0),
            }
        }
    }

    impl ProviderAdapter for Flaky {
        fn start_session(
            &self,
            _: &LaunchRequest,
            _: crate::system::scheduler::runner::Spawned<'_>,
        ) -> Result<LaunchHandle, AdapterError> {
            self.starts.set(self.starts.get() + 1);
            if self.fail.get() {
                return Err(AdapterError::Failed("connection open failed".into()));
            }
            Ok(LaunchHandle {
                process: ProcessIdentity {
                    pid: 4000,
                    fingerprint: "fp".into(),
                },
                native_id: None,
            })
        }

        fn probe_session(&self, _: &Claim, _: Option<&ProcessIdentity>) -> ProbeState {
            ProbeState::Unknown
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
                title: "Run now",
                rank: 1,
            })
            .unwrap()
            .id;
        scheduler
            .configure_work(work, Provider::ClaudeCode, false)
            .unwrap();
        store
            .authorize_direct_execution(work, b"brief", "human", 1)
            .unwrap();
        (root, store, scheduler, work)
    }

    const P: [Provider; 1] = [Provider::ClaudeCode];

    #[test]
    fn a_failed_start_is_retried_once_when_due_and_not_before() {
        let (_root, store, scheduler, work) = setup();
        let adapter = Flaky::failing();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        runner.dispatch_work_now(work, 100, &P).unwrap();
        assert_eq!(adapter.starts.get(), 1);
        assert_eq!(
            scheduler.waiting_reason(work).unwrap(),
            Some(("retry_wait".to_owned(), Some(105)))
        );

        dispatch_due_retries(&scheduler, &runner, 104, &P);
        assert_eq!(adapter.starts.get(), 1);

        adapter.fail.set(false);
        dispatch_due_retries(&scheduler, &runner, 105, &P);
        assert_eq!(adapter.starts.get(), 2);
        // It is running now, so another sweep starts nothing.
        dispatch_due_retries(&scheduler, &runner, 106, &P);
        assert_eq!(adapter.starts.get(), 2);
    }

    #[test]
    fn a_failed_planning_start_is_retried_when_due() {
        let root = tempfile::tempdir().unwrap();
        let ws = root.path().join("ws");
        fs::create_dir(&ws).unwrap();
        let store = RuntimeStore::open(&root.path().join(crate::brand::DB_FILE)).unwrap();
        let scheduler = SchedulerStore::new(store.clone());
        // A request's planning run waits in the backlog, authorized to plan, with no contract.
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
        let adapter = Flaky::failing();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        runner.dispatch_work_now(work, 100, &P).unwrap();
        assert_eq!(adapter.starts.get(), 1);
        assert_eq!(
            scheduler.waiting_reason(work).unwrap(),
            Some(("retry_wait".to_owned(), Some(105)))
        );

        dispatch_due_retries(&scheduler, &runner, 104, &P);
        assert_eq!(adapter.starts.get(), 1);
        adapter.fail.set(false);
        dispatch_due_retries(&scheduler, &runner, 105, &P);
        assert_eq!(adapter.starts.get(), 2, "the plan is retried by itself");
    }

    #[test]
    fn an_exhausted_work_item_is_not_retried() {
        let (_root, store, scheduler, work) = setup();
        let adapter = Flaky::failing();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        let mut now = 100;
        runner.dispatch_work_now(work, now, &P).unwrap();
        for _ in 0..3 {
            now += 200;
            dispatch_due_retries(&scheduler, &runner, now, &P);
        }
        assert_eq!(adapter.starts.get(), 4);
        assert_eq!(
            scheduler.waiting_reason(work).unwrap(),
            Some(("retry_exhausted".to_owned(), None))
        );
        dispatch_due_retries(&scheduler, &runner, now + 1000, &P);
        assert_eq!(adapter.starts.get(), 4);
    }

    #[test]
    fn a_work_item_a_person_stopped_is_not_retried() {
        let (_root, store, scheduler, work) = setup();
        let adapter = Flaky::failing();
        let runner = RuntimeRunner::new(&store, &scheduler, &adapter);
        runner.dispatch_work_now(work, 100, &P).unwrap();
        let stopped = crate::system::cleanup::RunEnd::Stopped;
        assert!(store.finish_run(work, 150, stopped).unwrap());
        dispatch_due_retries(&scheduler, &runner, 200, &P);
        assert_eq!(adapter.starts.get(), 1);
    }
}
