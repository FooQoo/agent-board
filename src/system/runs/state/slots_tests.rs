//! The session limit of an agent, read in one place for the scheduler and the run state.

use super::facts::{SlotKind, agent_full, open_read_only};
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
fn a_queued_card_run_waits_for_a_slot_of_the_agent_its_card_has_now() {
    let db = Db::new();
    let now = crate::clock::now();
    let card = db
        .files
        .create_task(
            &db.project,
            crate::domain::NewTask {
                title: "Card".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nx\n"
                        .into(),
                assignee: crate::domain::Assignee::Ai,
                actor: crate::domain::Actor::Human,
                draft: None,
            },
            now,
        )
        .unwrap()
        .id;
    let busy = db.run(card + 1, "doing", "executing", None);
    db.dispatch(busy, "running");
    // A card's run keeps no agent: it waits for a slot of the card's agent, the full one.
    db.run(card, "doing", "ready", None);
    assert_eq!(
        derived(&db.facts(1), card),
        (RunState::Idle, Some(RunReason::SlotWait))
    );
    // Given to another agent while it waits, the run waits for that agent instead.
    let other = db
        .files
        .register_agent(
            &db.project,
            "Codex",
            crate::business::store::AgentRoles::BOTH,
            None,
            now,
        )
        .unwrap()
        .id;
    db.files
        .assign_task_agent(
            &db.project,
            card,
            Some(&other),
            &crate::system::runs::state::overlay_tasks,
            now,
        )
        .unwrap();
    assert_eq!(
        derived(&db.facts(1), card),
        (RunState::Idle, Some(RunReason::Queued))
    );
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
        agent_full(
            &db.files,
            &connection,
            db.project.as_str(),
            agent,
            SlotKind::Execution,
        )
        .unwrap()
        .unwrap()
    };
    assert_eq!(full(&db.agent).map(|limit| limit.limit), Some(1));
    // An agent archived while a run of it waits keeps its limit, so the run waits for a slot
    // and then starts: it holds no other run up.
    db.files
        .archive_agent(
            &db.project,
            &db.agent,
            &crate::system::runs::state::overlay_tasks,
            crate::clock::now(),
        )
        .unwrap();
    assert_eq!(full(&db.agent).map(|limit| limit.limit), Some(1));
    assert_eq!(
        derived(&db.facts_unchanged(), 2),
        (RunState::Idle, Some(RunReason::SlotWait))
    );
    // An agent the registry does not have sets no limit.
    assert_eq!(full("A-999"), None);
}
