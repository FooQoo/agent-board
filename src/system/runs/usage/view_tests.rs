use serde_json::json;

use super::tests::{board, usage};
use super::*;

#[test]
fn a_card_usage_groups_attempts_by_run_and_a_run_without_a_report_is_null() {
    let board = board();
    let (first, session) = board.run(7);
    let attempt = board.attempt(session, 1);
    let (second, later) = board.run(7);
    board.attempt(later, 1);
    board
        .store
        .record_attempt_usage(attempt, &usage(100, 20, Some(0.5)), 1)
        .unwrap();

    let body = view::card_usage(&board.store, "p", 7).unwrap();
    assert_eq!(body["usage"]["tokens"]["input"], 100);
    assert_eq!(body["usage"]["tokens"]["total"], 131);
    assert_eq!(body["usage"]["costs"][0]["amount"], 0.5);
    assert_eq!(body["usage"]["recordedAttempts"], 1);
    assert_eq!(body["usage"]["unrecordedAttempts"], 1);
    let runs = body["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(
        (runs[0]["run"].clone(), runs[0]["workId"].clone()),
        (1.into(), first.0.into())
    );
    assert_eq!(runs[0]["usage"]["tokens"]["output"], 20);
    assert_eq!(runs[1]["run"], 2);
    assert_eq!(runs[1]["workId"], second.0);
    assert!(runs[1]["usage"].is_null());

    // A card that never ran has nothing.
    let never = view::card_usage(&board.store, "p", 99).unwrap();
    assert_eq!(never, json!({"usage": null, "runs": []}));
}

#[test]
fn a_run_total_adds_its_attempts_and_is_empty_for_none() {
    let board = board();
    let (work, session) = board.run(7);
    let one = board.attempt(session, 1);
    board.attempt(session, 2);
    board
        .store
        .record_attempt_usage(one, &usage(4, 1, None), 1)
        .unwrap();
    let total = board.store.work_usage(work.0).unwrap();
    assert_eq!((total.recorded, total.unrecorded), (1, 1));
    assert_eq!(total.tokens.input, 4);
    assert_eq!(
        board.store.work_usage(12345).unwrap(),
        UsageTotal::default()
    );
    assert!(view::usage_json(&UsageTotal::default()).is_null());
}

#[test]
fn the_per_card_totals_come_from_one_read_and_leave_out_epics_and_idle_cards() {
    let board = board();
    let (_, s7) = board.run(7);
    let a = board.attempt(s7, 1);
    let (_, s7b) = board.run(7);
    let b = board.attempt(s7b, 1);
    let (_, s8) = board.run(8);
    board.attempt(s8, 1);
    let key = board.store.epic_run_key("p", "E", 1).unwrap();
    let (_, se) = board.run(key);
    let e = board.attempt(se, 1);
    for (attempt, tokens, cost) in [(a, 10, Some(0.25)), (b, 20, Some(0.25)), (e, 999, None)] {
        board
            .store
            .record_attempt_usage(attempt, &usage(tokens, 0, cost), 1)
            .unwrap();
    }
    let totals = board.store.project_card_usage("p").unwrap();
    assert_eq!(totals.len(), 2, "epic runs are not cards");
    assert_eq!(totals[&7].tokens.input, 30);
    assert_eq!(totals[&7].costs[0].amount, 0.5);
    assert_eq!((totals[&7].recorded, totals[&7].unrecorded), (2, 0));
    assert_eq!((totals[&8].recorded, totals[&8].unrecorded), (0, 1));
    let json = view::card_totals_json(&board.store, "p").unwrap();
    assert_eq!(json[&7]["tokens"]["input"], 30);
    assert!(json[&8].is_null());
    assert!(board.store.project_card_usage("other").unwrap().is_empty());
}

#[test]
fn an_epic_usage_adds_its_cards_and_its_own_run() {
    let board = board();
    let (_, s1) = board.run(1);
    let a = board.attempt(s1, 1);
    let (_, s2) = board.run(2);
    let b = board.attempt(s2, 1);
    // Card 3 is in the epic but never ran; card 4 is not in the epic.
    let (_, s4) = board.run(4);
    let other = board.attempt(s4, 1);
    let key = board.store.epic_run_key("p", "E", 1).unwrap();
    let (_, se) = board.run(key);
    let run = board.attempt(se, 1);
    for (attempt, tokens, cost) in [
        (a, 10, Some(0.25)),
        (b, 20, None),
        (other, 5000, None),
        (run, 100, Some(1.0)),
    ] {
        board
            .store
            .record_attempt_usage(attempt, &usage(tokens, 0, cost), 1)
            .unwrap();
    }
    let body = view::epic_usage(&board.store, "p", "E", &[1, 2, 3]).unwrap();
    assert_eq!(body["cardCount"], 3);
    assert_eq!(body["cards"]["tokens"]["input"], 30);
    assert_eq!(body["cards"]["costs"][0]["amount"], 0.25);
    assert_eq!(body["run"]["tokens"]["input"], 100);
    assert_eq!(body["total"]["tokens"]["input"], 130);
    assert_eq!(body["total"]["costs"][0]["amount"], 1.25);
    assert_eq!(body["total"]["recordedAttempts"], 3);

    let empty = view::epic_usage(&board.store, "p", "NONE", &[]).unwrap();
    assert_eq!(
        empty,
        json!({"total": null, "cards": null, "run": null, "cardCount": 0})
    );
}
