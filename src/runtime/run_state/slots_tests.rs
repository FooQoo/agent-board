//! The session limit of an agent, read in one place for the scheduler and the run state.

use super::facts::{agent_full, open_read_only};
use super::facts_tests::{Db, derived};
use crate::domain::{RunReason, RunState};

#[test]
fn a_full_agent_holds_a_queued_run_back_with_its_reason() {
    let db = Db::new();
    let busy = db.run(1, "doing", "executing", Some(db.agent.as_str()));
    db.dispatch(busy, "running");
    db.run(2, "doing", "ready", Some(db.agent.as_str()));
    let full = db.facts(1);
    assert_eq!(derived(&full, 1), (RunState::Running, None));
    assert_eq!(
        derived(&full, 2),
        (RunState::Idle, Some(RunReason::SlotWait))
    );
    let room = db.facts(2);
    assert_eq!(derived(&room, 2), (RunState::Idle, Some(RunReason::Queued)));
}

#[test]
fn the_session_limit_is_read_in_one_place_and_an_archived_agent_keeps_it() {
    let db = Db::new();
    let busy = db.run(1, "doing", "executing", Some(db.agent.as_str()));
    db.dispatch(busy, "running");
    db.run(2, "doing", "ready", Some(db.agent.as_str()));
    db.set_limit(1);
    let full = |agent: &str| {
        let connection = open_read_only(&db.path).unwrap();
        agent_full(&db.files, &connection, db.project.as_str(), agent)
            .unwrap()
            .unwrap()
    };
    assert_eq!(full(&db.agent).map(|limit| limit.limit), Some(1));
    // An agent archived while a run of it waits keeps its limit, so the run waits for a slot
    // and then starts: it holds no other run up.
    db.files
        .archive_agent(&db.project, &db.agent, crate::clock::now())
        .unwrap();
    assert_eq!(full(&db.agent).map(|limit| limit.limit), Some(1));
    assert_eq!(
        derived(&db.facts_unchanged(), 2),
        (RunState::Idle, Some(RunReason::SlotWait))
    );
    // An agent the registry does not have sets no limit.
    assert_eq!(full("A-999"), None);
}
