//! The connections of a run that ends.

use super::*;

#[test]
fn an_archived_card_keeps_no_connection_of_its_run() {
    let fx = fx();
    let claim = fx.claimed(1);
    let connections = RunConnections::new(&fx.shared, fx.host.store.clone());
    let secret = connections.allocate(&claim).unwrap().unwrap();
    fx.running_on(&secret);
    let card = || fx.files.task(&fx.project, fx.task).unwrap();
    assert!(card().run_connection_id.is_some());
    fx.files.archive_task(&fx.project, fx.task, t0()).unwrap();
    // The process left without the worker releasing its connection.
    fx.host.scheduler.release_unstarted(&claim).unwrap();

    assert_eq!(fx.end(claim.work_id, RunEnd::Finished), Ended::Released);
    assert!(card().run_connection_id.is_none());
    assert!(
        fx.files
            .verify_connection(&fx.project, &secret, t0())
            .is_err()
    );
}

#[test]
fn ending_an_earlier_run_leaves_the_connection_of_a_later_one() {
    let fx = fx();
    let first = fx.claimed(1);
    fx.host.scheduler.release_unstarted(&first).unwrap();
    let second = fx.claimed(2);
    let connections = RunConnections::new(&fx.shared, fx.host.store.clone());
    let secret = connections.allocate(&second).unwrap().unwrap();
    fx.running_on(&secret);
    assert_eq!(fx.end(first.work_id, RunEnd::Stopped), Ended::Released);
    assert!(
        fx.files
            .verify_connection(&fx.project, &secret, t0())
            .is_ok()
    );
    let card = fx.files.task(&fx.project, fx.task).unwrap();
    assert!(card.run_connection_id.is_some());
}
