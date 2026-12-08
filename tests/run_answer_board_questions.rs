//! The board's own questions send nothing to the agent: the question of a held final result, and
//! a notice. The provider is a stand-in `claude` (see `support/answer_board.rs`).

#[path = "support/answer_board.rs"]
mod answer_board;
mod common;

use std::time::Duration;

use answer_board::Board;

#[test]
fn a_notice_and_the_question_of_a_held_final_result_are_not_given_to_the_agent() {
    let board = Board::start(
        true,
        1,
        false,
        r#""$AGB" --project Alpha message ask --actor ai --no-wait --task "$CARD" \
  --questions-json '{"questions":[{"body":"I picked plan A.","choices":[]}]}' > "$OUT/notice.txt" 2>&1
"$AGB" --project Alpha message ask --actor ai --no-wait --kind decision --task "$CARD" \
  --questions-json '{"questions":[{"body":"Hold the result?","choices":[{"id":"remove","label":"Remove"},{"id":"continue","label":"Continue"},{"id":"stop","label":"Stop"}]}]}' > "$OUT/gate.txt" 2>&1"#,
        "true",
    );
    assert_eq!(board.run(false), 202);
    board.wait_for("the first run to end", |b| b.run_state(false) == "ended");
    let (notice, gate) = ("Q-1", "Q-2");
    assert!(
        board.read("notice.txt").contains(notice),
        "{}",
        board.read("notice.txt")
    );
    assert!(
        board.read("gate.txt").contains(gate),
        "{}",
        board.read("gate.txt")
    );

    board.answer(notice, "ok");
    board.answer(gate, "continue");
    // Well past the grace time and several sweeps of the board.
    std::thread::sleep(Duration::from_secs(10));
    assert_eq!(board.starts(), 1, "no session was resumed for them");
    assert!(
        !board.accepted(gate),
        "the gate answer is not an agent's to take in"
    );
    assert!(
        board
            .history(board.cards[0])
            .iter()
            .all(|line| !line.contains("could not be given")),
        "{:?}",
        board.history(board.cards[0])
    );
}
