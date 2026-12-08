//! A person answers a question while the card's run is going and its session did not wait for
//! the answer (`message wait`): the board types the answer into the live session, as it does a
//! note, and accepts it. Nothing is stopped or started again. The provider is a stand-in `claude`
//! (see `support/answer_board.rs`).

#[path = "support/answer_board.rs"]
mod answer_board;
mod common;

use answer_board::Board;

#[test]
fn an_answer_given_while_the_run_goes_is_typed_into_its_live_session() {
    // The session asks, goes on with its turn, and records the next message it is given.
    let board = Board::start(
        true,
        1,
        false,
        r#"ask
touch "$OUT/asked"
IFS= read -r second
printf '%s' "$second" > "$OUT/note-1.txt""#,
        "true",
    );
    assert_eq!(board.run(false), 202);
    board.wait_for("the session to ask", |b| b.out.join("asked").exists());

    board.answer("Q-1", "a");
    board.wait_for("the answer to reach the running session", |b| {
        b.out.join("note-1.txt").exists()
    });
    let message = board.read("note-1.txt");
    assert!(
        message.contains("answered questions you asked on card #"),
        "{message}"
    );
    assert!(message.contains("Q-1"), "{message}");
    assert!(message.contains("Choice: Plan A"), "{message}");
    board.wait_for("the answer to be accepted", |b| b.accepted("Q-1"));
    board.wait_for("the run to end", |b| b.run_state(false) == "ended");

    // The run was never stopped, and no other session was started for the answer.
    assert_eq!(board.starts(), 1);
    let run = board.json(&format!("tasks/{}/run", board.cards[0]));
    assert_eq!(run["exitCode"], 0, "{run}");
    assert_eq!(run["stopped"], false, "{run}");
}
