//! A person answers the question a card's run asked after the run ended: the board resumes the
//! card's saved session with the answer as its first message, accepts the answer, says so once
//! in the card's history, and the card is Running again. The provider is a stand-in `claude`
//! (see `support/answer_board.rs`).

#[path = "support/answer_board.rs"]
mod answer_board;
mod common;

use answer_board::Board;

#[test]
fn an_answer_resumes_the_saved_session_of_the_card_that_asked() {
    // The first run asks and ends; the resumed run holds until `go`, so the card is seen running.
    let board = Board::start(
        true,
        1,
        false,
        "ask",
        r#"touch "$OUT/second-started"
i=0
while [ ! -f "$OUT/go" ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done"#,
    );
    let card = board.cards[0];
    assert_eq!(board.run(false), 202);
    board.wait_for("the first run to end", |b| b.run_state(false) == "ended");
    assert!(
        board.read("ask-1.txt").contains("Q-1"),
        "{}",
        board.read("ask-1.txt")
    );

    // Nobody answered yet: the run is not resumed, however often the board looks.
    std::thread::sleep(std::time::Duration::from_secs(5));
    assert_eq!(board.starts(), 1);

    board.answer("Q-1", "b");
    board.wait_for("the saved session to resume", |b| {
        b.out.join("second-started").exists()
    });
    assert_eq!(board.starts(), 2);
    let args = board.read("args-2.txt");
    assert!(args.lines().any(|l| l == "--resume"), "{args}");
    // The answer is the first thing the resumed session reads, with the card's continuation.
    let first = board.read("stdin-2.txt");
    assert!(first.contains("Answers to your questions"), "{first}");
    assert!(first.contains("### Q-1: Which plan?"), "{first}");
    assert!(first.contains("Choice: Plan B (`b`)"), "{first}");
    assert!(first.contains("Continue the work of board task"), "{first}");

    // The answer was taken in, and the card is Running again.
    board.wait_for("the answer to be accepted", |b| b.accepted("Q-1"));
    assert_eq!(board.run_state(false), "running");
    assert_eq!(board.card_state(card), "running");

    // The card's history says it resumed after the answer, once, however long the board looks.
    std::thread::sleep(std::time::Duration::from_secs(5));
    let resumed: Vec<String> = board
        .history(card)
        .into_iter()
        .filter(|line| line.contains("Resumed after the answers to Q-1"))
        .collect();
    assert_eq!(resumed.len(), 1, "{:?}", board.history(card));
    assert_eq!(board.starts(), 2, "one resume for the one answer");
}
