//! An answer that cannot continue the run (the card's agent has no tool): the card is left as it
//! is, the reason is written once into its history however often the board tries, and the answer
//! stays for the agent to find in the progress table. The provider is a stand-in `claude` (see
//! `support/answer_board.rs`).

#[path = "support/answer_board.rs"]
mod answer_board;
mod common;

use std::time::Duration;

use answer_board::Board;
use board_core::business::store::AgentRoles;
use chrono::Utc;

#[test]
fn a_refused_resume_leaves_the_card_as_it_is_and_says_why_once() {
    let board = Board::start(true, 1, false, "ask", "true");
    let card = board.cards[0];
    assert_eq!(board.run(false), 202);
    board.wait_for("the first run to end", |b| b.run_state(false) == "ended");
    // The card's agent loses its tool: the saved session cannot be resumed by anyone.
    let plain = board
        .store
        .register_agent(&board.project, "Plain", AgentRoles::NONE, None, Utc::now())
        .unwrap();
    board
        .store
        .assign_task_agent(
            &board.project,
            card,
            Some(&plain.id),
            &board_core::system::runs::state::overlay_tasks,
            Utc::now(),
        )
        .unwrap();
    board.answer("Q-1", "a");
    let before = board.card_state(card);

    board.wait_for("the reason in the card's history", |b| {
        b.history(card)
            .iter()
            .any(|line| line.contains("could not be given to the agent"))
    });
    // Several sweeps more: the same reason is not written again, and nothing else changed.
    std::thread::sleep(Duration::from_secs(8));
    let said: Vec<String> = board
        .history(card)
        .into_iter()
        .filter(|line| line.contains("could not be given to the agent"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("Q-1"), "{said:?}");
    assert_eq!(board.starts(), 1);
    assert_eq!(board.card_state(card), before);
    assert!(!board.accepted("Q-1"));
}
