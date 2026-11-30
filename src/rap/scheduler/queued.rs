//! The sweep's two jobs for card runs a person started with "Run now": telling the
//! scheduler which sessions wait for an answer, and starting the runs that were accepted
//! while every execution slot was busy.

use std::path::Path;
use std::str::FromStr;

use super::{Provider, RapRunner, SchedulerStore};
use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::rap::WorkId;

impl SchedulerStore {
    /// The running sessions of board cards: work id, project, and card.
    fn running_cards(&self) -> Result<Vec<(WorkId, String, i64)>, crate::rap::RapError> {
        self.store.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT d.work_id, b.project_id, b.task_id FROM scheduler_dispatches d
                 JOIN board_runs b ON b.work_id = d.work_id
                 WHERE d.state = 'running' AND b.task_id IS NOT NULL",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((WorkId(row.get(0)?), row.get(1)?, row.get(2)?))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    /// The card runs that were accepted but hold no session yet, in board order. A run that
    /// ended, was stopped by a person, or waits for a retry is not listed.
    fn queued_card_runs(&self) -> Result<Vec<WorkId>, crate::rap::RapError> {
        self.store.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT w.id FROM work_items w
                 JOIN board_runs b ON b.work_id = w.id
                 JOIN scheduler_work sw ON sw.work_id = w.id
                 WHERE b.task_id IS NOT NULL AND b.ended_at IS NULL AND b.stopped_at IS NULL
                   AND w.lane IN ('todo', 'doing') AND w.phase = 'ready'
                   AND sw.waiting_reason IS NULL
                   AND NOT EXISTS (SELECT 1 FROM scheduler_dispatches d
                                   WHERE d.work_id = w.id AND d.state != 'released')
                 ORDER BY w.rank, w.id",
            )?;
            let ids = statement.query_map([], |row| Ok(WorkId(row.get(0)?)))?;
            Ok(ids.collect::<Result<Vec<_>, _>>()?)
        })
    }
}

/// Records which running card sessions wait for a person's answer, so that they stop using an
/// execution slot. A card that cannot be read is not counted as waiting.
pub(super) fn refresh_waiting(scheduler: &SchedulerStore, shared: &Path) {
    let Ok(cards) = scheduler.running_cards() else {
        return;
    };
    let files = FileStore::open(shared);
    let waiting: Vec<WorkId> = cards
        .into_iter()
        .filter(|(_, project, task)| {
            ProjectId::from_str(project)
                .ok()
                .and_then(|project| files.task(&project, *task).ok())
                .is_some_and(|task| task.awaiting_answer)
        })
        .map(|(work, _, _)| work)
        .collect();
    if let Err(error) = scheduler.set_waiting(&waiting) {
        eprintln!("scheduler: recording waiting sessions failed: {error}");
    }
}

/// Starts the accepted card runs that a free slot and workspace now allow.
pub(super) fn dispatch_queued(
    scheduler: &SchedulerStore,
    runner: &RapRunner<'_>,
    now: i64,
    providers: &[Provider],
) {
    match scheduler.queued_card_runs() {
        Ok(queued) => {
            for work_id in queued {
                if let Err(error) = runner.dispatch_work_now(work_id, now, providers) {
                    eprintln!(
                        "scheduler: starting queued work {} failed: {error}",
                        work_id.0
                    );
                }
            }
        }
        Err(error) => eprintln!("scheduler: listing queued runs failed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::rap::scheduler::runner::{
        AdapterError, LaunchHandle, LaunchRequest, ProbeState, ProviderAdapter,
    };
    use crate::rap::scheduler::{Claim, Hold, ProcessIdentity, StoppedOutcome};
    use crate::rap::{NewWork, RapStore, SessionPhase, WorkKind};

    /// Starts every session successfully and counts the starts.
    #[derive(Default)]
    struct Fake {
        starts: Cell<u32>,
    }

    impl ProviderAdapter for Fake {
        fn start_session(&self, _: &LaunchRequest) -> Result<LaunchHandle, AdapterError> {
            self.starts.set(self.starts.get() + 1);
            Ok(LaunchHandle {
                process: ProcessIdentity {
                    pid: 4000 + self.starts.get(),
                    fingerprint: "fp".into(),
                },
                native_id: None,
            })
        }

        fn probe_session(&self, _: &Claim, _: Option<&ProcessIdentity>) -> ProbeState {
            ProbeState::Unknown
        }
    }

    const P: [Provider; 1] = [Provider::ClaudeCode];

    struct Fixture {
        _root: tempfile::TempDir,
        store: RapStore,
        scheduler: SchedulerStore,
        dirs: Vec<PathBuf>,
        rank: Cell<i64>,
    }

    impl Fixture {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let dirs = ["a", "b"]
                .map(|name| {
                    let dir = root.path().join(name);
                    fs::create_dir(&dir).unwrap();
                    fs::canonicalize(dir).unwrap()
                })
                .to_vec();
            let store = RapStore::open(&root.path().join("rap.db")).unwrap();
            let scheduler = SchedulerStore::new(store.clone());
            // These tests are about one execution slot, whatever the product default is.
            scheduler
                .set_settings(super::super::SchedulerSettings {
                    max_sessions: std::num::NonZeroU32::new(1).unwrap(),
                })
                .unwrap();
            Self {
                _root: root,
                store,
                scheduler,
                dirs,
                rank: Cell::new(0),
            }
        }

        fn work(&self, dir: usize, planning: bool, card: Option<i64>) -> WorkId {
            self.rank.set(self.rank.get() + 1);
            let work = self
                .store
                .create_work(NewWork {
                    project_id: "demo",
                    workspace: &self.dirs[dir],
                    kind: WorkKind::Task,
                    parent_epic_id: None,
                    title: "work",
                    rank: self.rank.get(),
                })
                .unwrap()
                .id;
            self.scheduler
                .configure_work(work, Provider::ClaudeCode, planning)
                .unwrap();
            if !planning {
                self.store
                    .authorize_direct_execution(work, b"brief", "human", 1)
                    .unwrap();
            }
            if let Some(card) = card {
                self.store.link_board_run(work, "demo", card).unwrap();
            }
            work
        }

        fn hold(&self, dir: usize) -> Option<Hold> {
            self.scheduler
                .run_hold(SessionPhase::Execution, &self.dirs[dir])
                .unwrap()
        }
    }

    #[test]
    fn a_planning_session_blocks_no_execution_run() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RapRunner::new(&fx.store, &fx.scheduler, &adapter);
        let plan = fx.work(0, true, None);
        assert!(runner.dispatch_work_now(plan, 10, &P).unwrap().is_some());
        // The planning session holds neither the slot nor the workspace.
        assert_eq!(fx.hold(0), None);
        let card = fx.work(0, false, Some(1));
        assert!(runner.dispatch_work_now(card, 11, &P).unwrap().is_some());
        assert_eq!(adapter.starts.get(), 2);
        // A second execution run is held by the first, not by the planning session.
        assert!(matches!(fx.hold(1), Some(Hold::Capacity(_))));
    }

    #[test]
    fn a_session_waiting_for_an_answer_gives_back_its_slot_but_not_its_workspace() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RapRunner::new(&fx.store, &fx.scheduler, &adapter);
        let first = fx.work(0, false, Some(1));
        runner.dispatch_work_now(first, 10, &P).unwrap().unwrap();
        let other = fx.work(1, false, Some(2));
        assert!(matches!(fx.hold(1), Some(Hold::Capacity(_))));
        assert!(runner.dispatch_work_now(other, 11, &P).unwrap().is_none());

        fx.scheduler.set_waiting(&[first]).unwrap();
        assert_eq!(fx.hold(1), None);
        // The waiting session may have edited its workspace, so that stays held.
        assert!(matches!(fx.hold(0), Some(Hold::Capacity(_))));
        assert!(runner.dispatch_work_now(other, 12, &P).unwrap().is_some());
    }

    #[test]
    fn a_queued_run_starts_when_the_running_session_ends() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RapRunner::new(&fx.store, &fx.scheduler, &adapter);
        let first = fx.work(0, false, Some(1));
        let claim = runner.dispatch_work_now(first, 10, &P).unwrap().unwrap();
        let queued = fx.work(0, false, Some(2));
        assert!(matches!(fx.hold(0), Some(Hold::Capacity(_))));

        dispatch_queued(&fx.scheduler, &runner, 11, &P);
        assert_eq!(adapter.starts.get(), 1, "the slot is still taken");
        assert_eq!(fx.scheduler.queued_card_runs().unwrap(), vec![queued]);

        fx.scheduler
            .confirm_stopped(&claim, StoppedOutcome::Verify)
            .unwrap();
        dispatch_queued(&fx.scheduler, &runner, 12, &P);
        assert_eq!(adapter.starts.get(), 2);
        assert!(fx.scheduler.queued_card_runs().unwrap().is_empty());
    }

    #[test]
    fn a_canceled_card_run_is_not_started_from_the_queue() {
        let fx = Fixture::new();
        let canceled = fx.work(0, false, Some(1));
        assert_eq!(fx.scheduler.queued_card_runs().unwrap(), vec![canceled]);
        fx.store.cancel_failed_board_run(canceled.0).unwrap();
        assert!(fx.scheduler.queued_card_runs().unwrap().is_empty());
    }
}
