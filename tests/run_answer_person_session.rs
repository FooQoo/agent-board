//! A card the board ran once and a person then works in their own session: the question that
//! session asks is the session's. Answering it starts no run of the board, and the answer stays
//! for the session to take in. The provider is a stand-in `claude` (see
//! `support/answer_board.rs`).

#[path = "support/answer_board.rs"]
mod answer_board;
mod common;

use std::time::Duration;

use answer_board::Board;

#[test]
fn a_question_a_persons_own_session_asked_is_not_answered_into_a_new_board_run() {
    let board = Board::start(true, 1, false, "true", "true");
    let card = board.cards[0].to_string();
    assert_eq!(board.run(false), 202);
    board.wait_for("the board's run to end", |b| b.run_state(false) == "ended");

    // A person's session takes the card up and asks.
    let home = board.home.path();
    let secret = common::connect_default_agent(home, "Alpha");
    let ask = serde_json::json!({"questions": [{
        "body": "Which plan?",
        "choices": [{"id": "a", "label": "Plan A"}, {"id": "b", "label": "Plan B"}]
    }]})
    .to_string();
    let (code, _, err) = common::run_cli_with_connection(
        home,
        &secret,
        &[
            "--project",
            "Alpha",
            "state",
            &card,
            "running",
            "--actor",
            "ai",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = common::run_cli_with_connection(
        home,
        &secret,
        &[
            "--project",
            "Alpha",
            "message",
            "ask",
            "--actor",
            "ai",
            "--no-wait",
            "--kind",
            "decision",
            "--task",
            &card,
            "--questions-json",
            &ask,
        ],
    );
    assert_eq!(code, 0, "{out} {err}");

    board.answer("Q-1", "b");
    // Well past the grace time and several sweeps of the board.
    std::thread::sleep(Duration::from_secs(10));
    assert_eq!(board.starts(), 1, "no run of the board was started");
    assert!(!board.accepted("Q-1"), "the answer waits for the session");
    assert!(
        board
            .history(board.cards[0])
            .iter()
            .all(|line| !line.contains("could not be given")),
        "{:?}",
        board.history(board.cards[0])
    );
}
