//! A person answers the question an epic's run asked: the epic's run receives the answer the same
//! way a card's run does. The provider is a stand-in `claude` (see `support/answer_board.rs`).

#[path = "support/answer_board.rs"]
mod answer_board;
mod common;

use answer_board::Board;

#[test]
fn an_answer_resumes_the_saved_session_of_the_epic_run_that_asked() {
    let board = Board::start(
        true,
        2,
        true,
        "ask",
        r#"touch "$OUT/second-started"
i=0
while [ ! -f "$OUT/go" ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done"#,
    );
    assert_eq!(board.run(true), 202);
    board.wait_for("the first run to end", |b| {
        b.starts() == 1 && b.read("ask-1.txt").contains("Q-1") && b.run_state(true) != "running"
    });

    board.answer("Q-1", "b");
    board.wait_for("the epic's saved session to resume", |b| {
        b.out.join("second-started").exists()
    });
    assert_eq!(board.starts(), 2);
    let args = board.read("args-2.txt");
    assert!(args.lines().any(|l| l == "--resume"), "{args}");
    let first = board.read("stdin-2.txt");
    assert!(first.contains("Answers to your questions"), "{first}");
    assert!(first.contains("### Q-1: Which plan?"), "{first}");
    assert!(first.contains("Choice: Plan B (`b`)"), "{first}");
    assert!(first.contains("# Epic RUN: Run it"), "{first}");

    board.wait_for("the answer to be accepted", |b| b.accepted("Q-1"));
    assert_eq!(board.run_state(true), "running");
    // The card that asked says it resumed after the answer, once.
    std::thread::sleep(std::time::Duration::from_secs(5));
    let card = board.cards[0];
    let resumed = board
        .history(card)
        .into_iter()
        .filter(|line| line.contains("Resumed after the answers to Q-1"))
        .count();
    assert_eq!(resumed, 1, "{:?}", board.history(card));
    assert_eq!(board.starts(), 2);
}
