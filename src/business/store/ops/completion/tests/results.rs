//! Automatic Done follows the final result: it is recorded, every planned result is delivered,
//! and every condition the card still has is checked.

use super::*;

/// One checked condition, an intermediate plan (RP-1), and the final plan (RP-2).
const WITH_INTERMEDIATE: &str = "---\nacceptance:\n  - id: AC-1\n    text: First\n    done: true\nresultPlans:\n  - content: A first look\n    condition: Early\n  - content: The finished report\n    condition: At the end\n    final: true\n---\n\nWork.\n";

fn status(f: &Fixture, id: i64) -> Column {
    f.store.task(&f.project, id).unwrap().task_status
}

fn done_entries(f: &Fixture, id: i64) -> usize {
    f.store
        .task(&f.project, id)
        .unwrap()
        .history
        .iter()
        .filter(|entry| entry.reason == super::super::AUTO_DONE_REASON)
        .count()
}

/// Empty the conditions of a card in its file, as a person editing the file would.
fn clear_conditions(f: &Fixture, id: i64) {
    let stored = std::fs::read_to_string(f.path(id)).unwrap();
    let (_, history) = stored.split_once("history:").unwrap();
    std::fs::write(
        f.path(id),
        format!("---\nacceptance: []\nhistory:{history}"),
    )
    .unwrap();
}

#[test]
fn checked_conditions_without_a_final_result_do_not_complete_the_card() {
    let f = Fixture::new();
    let id = f.task("No result", Assignee::Ai, COMPLETE, false);

    f.store.auto_complete_all(at(2)).unwrap();

    assert_eq!(status(&f, id), Column::Todo);
    assert_eq!(done_entries(&f, id), 0);
}

#[test]
fn a_progress_result_is_not_a_final_result() {
    let f = Fixture::new();
    let id = f.task("Progress only", Assignee::Ai, COMPLETE, false);
    f.store
        .add_result(
            &f.project,
            id,
            result_input(ResultKind::Progress, None, "Half way."),
            at(1),
        )
        .unwrap();

    f.store.auto_complete_all(at(2)).unwrap();

    assert_eq!(status(&f, id), Column::Todo);
}

#[test]
fn a_final_result_with_every_condition_checked_completes_the_card_once() {
    for plan in [None, Some("RP-1")] {
        let f = Fixture::new();
        let id = f.task("Finished", Assignee::Ai, COMPLETE, false);
        let recorded = f
            .store
            .add_result(
                &f.project,
                id,
                result_input(ResultKind::Final, plan, "The work is finished."),
                at(1),
            )
            .unwrap();
        assert!(recorded.created);
        assert!(recorded.remaining_plans.is_empty());

        assert!(f.store.auto_complete_all(at(2)).unwrap());
        assert!(!f.store.auto_complete_all(at(3)).unwrap());

        let task = f.store.task(&f.project, id).unwrap();
        assert_eq!(task.task_status, Column::Done);
        assert_eq!(task.agent_status, RunState::Idle);
        assert_eq!(done_entries(&f, id), 1);
    }
}

#[test]
fn an_undelivered_intermediate_plan_keeps_a_final_result_from_completing() {
    let f = Fixture::new();
    let id = f.task("Two plans", Assignee::Ai, WITH_INTERMEDIATE, false);
    f.final_result(id, at(1));

    f.store.auto_complete_all(at(2)).unwrap();
    assert_eq!(status(&f, id), Column::Todo);

    f.store
        .add_result(
            &f.project,
            id,
            result_input(ResultKind::Progress, Some("RP-1"), "A first look is ready."),
            at(3),
        )
        .unwrap();

    assert!(f.store.auto_complete_all(at(4)).unwrap());
    assert_eq!(status(&f, id), Column::Done);
    assert_eq!(done_entries(&f, id), 1);
}

#[test]
fn a_card_with_no_conditions_completes_with_its_final_result() {
    let f = Fixture::new();
    // A card with no condition cannot be created in Todo, so empty its conditions in the file.
    let id = f.task("No conditions", Assignee::Ai, COMPLETE, false);
    f.final_result(id, at(1));
    clear_conditions(&f, id);

    assert!(f.store.auto_complete_all(at(2)).unwrap());

    assert_eq!(status(&f, id), Column::Done);
    assert_eq!(done_entries(&f, id), 1);
}

#[test]
fn an_unmet_condition_keeps_the_card_open_even_with_the_final_result() {
    let f = Fixture::new();
    let id = f.task("Unmet", Assignee::Ai, OPEN, false);
    f.final_result(id, at(1));

    f.store.auto_complete_all(at(2)).unwrap();
    assert_eq!(status(&f, id), Column::Todo);

    f.replace_description(id, COMPLETE);
    assert!(f.store.auto_complete_all(at(3)).unwrap());
    assert_eq!(status(&f, id), Column::Done);
}

#[test]
fn a_person_card_is_never_completed() {
    let f = Fixture::new();
    let id = f.task("Mine", Assignee::Human, COMPLETE, false);
    // A person's card may take a result or refuse it; it stays where it is either way.
    let _ = f.try_final_result(id, at(1));

    f.store.auto_complete_all(at(2)).unwrap();

    assert_eq!(status(&f, id), Column::Todo);
    assert_eq!(done_entries(&f, id), 0);
}

#[test]
fn a_final_result_without_a_plan_delivers_the_final_plan_and_lists_the_rest() {
    let f = Fixture::new();
    let id = f.task("Two plans", Assignee::Ai, WITH_INTERMEDIATE, false);

    let recorded = f
        .store
        .add_result(
            &f.project,
            id,
            result_input(ResultKind::Final, None, "The work is finished."),
            at(1),
        )
        .unwrap();

    assert!(recorded.created);
    assert_eq!(recorded.result.kind, ResultKind::Final);
    assert_eq!(recorded.result.plan_id.as_deref(), Some("RP-2"));
    let remaining: Vec<&str> = recorded
        .remaining_plans
        .iter()
        .map(|plan| plan.id.as_str())
        .collect();
    assert_eq!(remaining, ["RP-1"]);
    let saved = f.store.task(&f.project, id).unwrap();
    assert_eq!(saved.results.len(), 1);
    assert_eq!(saved.results[0].plan_id.as_deref(), Some("RP-2"));
}

#[test]
fn retrying_the_same_final_result_records_nothing_more() {
    let f = Fixture::new();
    let id = f.task("Retry", Assignee::Ai, COMPLETE, false);
    let input = || result_input(ResultKind::Final, None, "The work is finished.");

    let first = f.store.add_result(&f.project, id, input(), at(1)).unwrap();
    assert!(first.created);

    // The card completes in between, and the retry still finds its record.
    assert!(f.store.auto_complete_all(at(2)).unwrap());
    let retry = f.store.add_result(&f.project, id, input(), at(3)).unwrap();

    assert!(!retry.created);
    assert_eq!(retry.result.version, first.result.version);
    assert_eq!(retry.result.plan_id, first.result.plan_id);
    assert!(retry.remaining_plans.is_empty());
    assert_eq!(f.store.task(&f.project, id).unwrap().results.len(), 1);
    assert_eq!(status(&f, id), Column::Done);
}
