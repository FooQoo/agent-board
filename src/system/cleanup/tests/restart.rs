//! A stop that a restart interrupted ends through the same end of a run as any other.

use super::*;
use crate::system::scheduler::runner::{
    AdapterError, LaunchHandle, LaunchRequest, ProbeState, ProviderAdapter,
};
use crate::system::scheduler::{ProcessIdentity, RuntimeRunner, StoppedOutcome};

/// The adapter of a server that restarted: it has no child, so each recorded process is found
/// gone, and the stop that was asked for is read as a stop.
struct Restarted;

impl ProviderAdapter for Restarted {
    fn start_session(
        &self,
        _: &LaunchRequest,
        _: crate::system::scheduler::runner::Spawned<'_>,
    ) -> Result<LaunchHandle, AdapterError> {
        Err(AdapterError::Failed("no start in this test".into()))
    }

    fn probe_session(&self, _: &Claim, _: Option<&ProcessIdentity>) -> ProbeState {
        ProbeState::Stopped {
            outcome: StoppedOutcome::Canceled,
            plan_bytes: None,
            native_id: None,
        }
    }
}

fn reconcile(fx: &Fx) -> crate::system::scheduler::ReconcileReport {
    let host = &fx.host;
    RuntimeRunner::new(&host.store, &host.scheduler, &Restarted)
        .reconcile()
        .unwrap()
}

#[test]
fn a_stop_a_restart_interrupted_is_finished_like_any_other() {
    let fx = fx();
    let claim = fx.claimed(1);
    let work = claim.work_id;
    fx.worktree();
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'running', pid = 999999,
                 process_fingerprint = 'gone' WHERE work_id = ?1",
            [work.0],
        )
        .unwrap();
    // The stop was recorded, and the server went down before the run was closed.
    fx.host.store.request_board_run_stop(work, 20).unwrap();

    let report = reconcile(&fx);
    assert_eq!(report.confirmed_stopped, 1);
    assert_eq!(report.stopped, vec![work]);
    fx.host.end_stopped_runs(&fx.files, &report.stopped);

    let run = fx
        .host
        .store
        .board_run_state(fx.project.as_str(), fx.task)
        .unwrap();
    assert!(run.stopped);
    assert!(run.ended_at.is_some(), "the end of the run is recorded");
    assert_eq!(fx.worktree_state(), "ready", "the worktree is free again");
    let reserved = "SELECT COUNT(*) FROM scheduler_workspaces WHERE work_id = ?1";
    assert_eq!(fx.count(reserved, work), 0);
    let lane = "SELECT lane = 'canceled' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(lane, work), 1);
}

#[test]
fn a_stopped_run_that_never_started_is_ended_rather_than_queued_again() {
    let fx = fx();
    let claim = fx.claimed(1);
    let work = claim.work_id;
    fx.worktree();
    fx.host.store.request_board_run_stop(work, 20).unwrap();

    let report = reconcile(&fx);
    assert_eq!(report.released_unstarted, 1);
    assert_eq!(report.stopped, vec![work]);
    fx.host.end_stopped_runs(&fx.files, &report.stopped);

    let lane = "SELECT lane = 'canceled' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(lane, work), 1, "nothing starts it again");
    assert_eq!(fx.worktree_state(), "ready");
}

#[test]
fn a_run_with_no_stop_asked_for_is_left_to_its_retry() {
    let fx = fx();
    let claim = fx.claimed(1);
    let report = reconcile(&fx);
    assert_eq!(report.released_unstarted, 1);
    assert!(report.stopped.is_empty());
    let lane = "SELECT lane NOT IN ('done', 'canceled') FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(lane, claim.work_id), 1);
}
