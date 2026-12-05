//! The work item and the rows of a run that ends.

use super::*;

#[test]
fn a_queued_run_a_person_stops_ends_with_its_time_and_gives_everything_back() {
    let fx = fx();
    let work = fx.queued(1);
    fx.worktree();
    fx.conn
        .execute(
            "INSERT INTO scheduler_waiting (work_id) VALUES (?1)",
            [work.0],
        )
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Stopped), Ended::Released);

    let run = fx
        .host
        .store
        .board_run_state(fx.project.as_str(), fx.task)
        .unwrap();
    assert_eq!(run.state, "ended");
    assert_eq!(run.work_id, Some(work.0));
    assert!(run.stopped);
    assert!(run.ended_at.is_some());
    assert_eq!(fx.worktree_state(), "ready");
    let waiting = "SELECT COUNT(*) FROM scheduler_waiting WHERE work_id = ?1";
    assert_eq!(fx.count(waiting, work), 0);
    let lane = "SELECT lane = 'canceled' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(lane, work), 1);
    // Ending again finds nothing more to give back.
    assert_eq!(fx.end(work, RunEnd::Stopped), Ended::Released);
}

#[test]
fn a_run_that_holds_a_slot_is_never_closed_behind_the_workers_back() {
    let fx = fx();
    let claim = fx.claimed(1);
    let work = claim.work_id;
    // Reserved, with no process yet: nothing is recorded and nothing changes.
    assert_eq!(fx.end(work, RunEnd::Finished), Ended::Starting);
    assert_eq!(fx.end(work, RunEnd::Stopped), Ended::Starting);
    let stopped = "SELECT stopped_at IS NOT NULL FROM board_runs WHERE work_id = ?1";
    assert_eq!(fx.count(stopped, work), 0);
    let held =
        "SELECT COUNT(*) FROM scheduler_dispatches WHERE work_id = ?1 AND state != 'released'";
    assert_eq!(fx.count(held, work), 1);
    let reserved = "SELECT COUNT(*) FROM scheduler_workspaces WHERE work_id = ?1";
    assert_eq!(fx.count(reserved, work), 1);

    // A recorded process that has already left: the stop is recorded and the worker is left to
    // see the end, so the slot stays until it does.
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'running', pid = 999999,
                 process_fingerprint = 'gone' WHERE work_id = ?1",
            [work.0],
        )
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Finished), Ended::Stopping);
    assert_eq!(fx.count(stopped, work), 1);
    assert_eq!(fx.count(held, work), 1);

    // The worker saw it leave: the next call closes the run.
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'released' WHERE work_id = ?1",
            [work.0],
        )
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Finished), Ended::Released);
    assert_eq!(fx.count(reserved, work), 0);
    let done = "SELECT lane = 'done' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(done, work), 1);
}

#[test]
fn a_replaced_run_gives_way_only_while_it_waits() {
    let fx = fx();
    let claim = fx.claimed(1);
    assert_eq!(fx.end(claim.work_id, RunEnd::Replaced), Ended::Starting);
    let work = fx.queued(2);
    assert_eq!(fx.end(work, RunEnd::Replaced), Ended::Released);
    let run = "SELECT ended_at IS NULL AND stopped_at IS NULL FROM board_runs WHERE work_id = ?1";
    assert_eq!(fx.count(run, work), 1);
    let lane = "SELECT lane = 'canceled' FROM work_items WHERE id = ?1";
    assert_eq!(fx.count(lane, work), 1);
}

#[test]
fn a_deleted_cards_run_forgets_what_the_recovery_counted() {
    let fx = fx();
    let work = fx.queued(1);
    let owner = RunOwner::Card(fx.task);
    let store = &fx.host.store;
    store
        .record_recovery(fx.project.as_str(), &owner, "failed", 1, 0, None)
        .unwrap();
    store
        .record_recovery(fx.project.as_str(), &owner, "raised", 1, 0, Some("Q-1"))
        .unwrap();
    assert_eq!(fx.end(work, RunEnd::Deleted), Ended::Released);
    assert!(
        store
            .recovery_rows(fx.project.as_str(), &owner)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_end_of_an_earlier_run_leaves_the_worktree_a_later_run_of_the_card_holds() {
    let fx = fx();
    let earlier = fx.queued(1);
    let later = fx.queued(2);
    fx.worktree();
    let store = &fx.host.store;
    store
        .record_board_run_end(earlier, 10, Some(0), &[])
        .unwrap();
    assert_eq!(fx.worktree_state(), "in_use");
    assert!(store.finish_run(earlier, 11, RunEnd::Finished).unwrap());
    assert_eq!(fx.worktree_state(), "in_use");
    assert!(
        !store
            .release_unheld_worktree(fx.project.as_str(), fx.task)
            .unwrap()
    );
    assert!(store.finish_run(later, 12, RunEnd::Finished).unwrap());
    assert_eq!(fx.worktree_state(), "ready");
    // The time the process left stays the end of the earlier run.
    let ended = "SELECT ended_at FROM board_runs WHERE work_id = ?1";
    assert_eq!(fx.count(ended, earlier), 10);
}
