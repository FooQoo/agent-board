//! Workspace reservations that nothing needs any more.
//!
//! An execution that stops half way keeps its workspace reserved, because it may have edited
//! files that a second session could clash with. A planning session only reads, so its
//! reservation protects nothing once no dispatch holds it. A planning run that a restart cut
//! off waits for a retry that may never come (the retry sweep only picks up cards), so the
//! scheduler drops such reservations each time it reconciles, at start and afterwards.

use super::capacity::PLANNING_ONLY;
use super::{RapError, SchedulerStore};

impl SchedulerStore {
    /// Drops the workspace reservation of every work item whose latest session plans and that
    /// no dispatch holds. Returns how many were dropped. The next claim reserves again.
    pub fn release_idle_planning(&self) -> Result<usize, RapError> {
        let planning = PLANNING_ONLY.replace("{w}", "r.work_id");
        self.store.write(|tx| {
            Ok(tx.execute(
                &format!(
                    "DELETE FROM scheduler_workspaces WHERE work_id IN (
                        SELECT r.work_id FROM scheduler_workspaces r
                        WHERE {planning} AND NOT EXISTS (
                            SELECT 1 FROM scheduler_dispatches d
                            WHERE d.work_id = r.work_id AND d.state != 'released'
                        )
                     )"
                ),
                [],
            )?)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::num::NonZeroU32;

    use super::*;
    use crate::rap::scheduler::{Provider, SchedulerSettings, StoppedOutcome};
    use crate::rap::{NewWork, RapStore, WorkId, WorkKind};

    fn reserved(store: &RapStore, work: WorkId) -> bool {
        store
            .read(|conn| {
                Ok(conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM scheduler_workspaces WHERE work_id = ?1)",
                    [work.0],
                    |row| row.get(0),
                )?)
            })
            .unwrap()
    }

    fn setup() -> (tempfile::TempDir, RapStore, SchedulerStore, WorkId, WorkId) {
        let root = tempfile::tempdir().unwrap();
        let ws = root.path().join("ws");
        fs::create_dir(&ws).unwrap();
        let store = RapStore::open(&root.path().join("rap.db")).unwrap();
        let scheduler = SchedulerStore::new(store.clone());
        scheduler
            .set_settings(SchedulerSettings {
                max_sessions: NonZeroU32::new(2).unwrap(),
            })
            .unwrap();
        let new = |title| {
            store
                .create_work(NewWork {
                    project_id: "demo",
                    workspace: &ws,
                    kind: WorkKind::Task,
                    parent_epic_id: None,
                    title,
                    rank: 1,
                })
                .unwrap()
                .id
        };
        let (plan, build) = (new("Plan request"), new("Build feature"));
        (root, store, scheduler, plan, build)
    }

    #[test]
    fn an_interrupted_planning_run_gives_its_workspace_back_but_an_execution_keeps_it() {
        let (_root, store, scheduler, plan, build) = setup();
        // A planning run that a restart cut off: it waits for a retry with its reservation.
        scheduler
            .configure_work(plan, Provider::Codex, true)
            .unwrap();
        let claim = scheduler
            .claim_work_now(plan, 10, &[Provider::Codex])
            .unwrap()
            .unwrap();
        assert!(scheduler.begin_launch(&claim).unwrap());
        // While its session runs, the reservation stays.
        assert_eq!(scheduler.release_idle_planning().unwrap(), 0);
        assert!(reserved(&store, plan));
        scheduler
            .confirm_stopped(&claim, StoppedOutcome::Retry { now: 20 })
            .unwrap();
        assert!(reserved(&store, plan));

        // An execution that stopped half way in the same folder.
        scheduler
            .configure_work(build, Provider::Codex, false)
            .unwrap();
        store
            .authorize_direct_execution(build, b"Build it", "human", 30)
            .unwrap();
        let run = scheduler
            .claim_work_now(build, 31, &[Provider::Codex])
            .unwrap()
            .unwrap();
        assert!(scheduler.begin_launch(&run).unwrap());
        scheduler
            .confirm_stopped(&run, StoppedOutcome::Retry { now: 40 })
            .unwrap();

        assert_eq!(scheduler.release_idle_planning().unwrap(), 1);
        assert!(!reserved(&store, plan));
        assert!(reserved(&store, build));
    }
}
