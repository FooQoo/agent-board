//! Turn rules about questions put on the board with `message ask`: images,
//! the copy in the chat, and waiting for the answer.

use super::commands::{ends_with_question, runs_cli, tokens};
use super::rules::produced_image;
use super::{Call, Facts, Finding};

fn is_ask(call: &Call) -> bool {
    runs_cli(&call.command, &[&["message", "ask"]])
}

/// A real ask: not a call that only prints the help text.
fn is_real_ask(call: &Call) -> bool {
    is_ask(call)
        && !tokens(&call.command)
            .iter()
            .any(|t| matches!(*t, "--help" | "-h"))
}

/// The ask carries an image: an `images` field or an `attachment:` reference.
fn carries_image(call: &Call) -> bool {
    let lower = call.command.to_ascii_lowercase();
    lower.contains("images\"") || lower.contains("attachment:")
}

/// The turn produced an image and asked a question that carries none.
pub fn question_images(facts: &Facts) -> Vec<Finding> {
    let calls = facts.calls();
    if !calls.iter().any(is_real_ask)
        || !calls.iter().any(produced_image)
        || calls
            .iter()
            .any(|c| carries_image(c) || runs_cli(&c.command, &[&["attachment", "add"]]))
    {
        return Vec::new();
    }
    vec![Finding::new(facts.lang.pick(
        "You produced an image and asked a question with no image. If the question is about something visual, attach the images (`agboard attachment add`, then `images` or `![](attachment:<id>)`).",
        "画像を生成したのに、画像のない質問を起票しました。見た目についての質問なら、画像を添付してください(`agboard attachment add` のあと、`images` または `![](attachment:<id>)` で指定します)。",
    ))]
}

/// The turn asked a question on the board and the reply never shows its Q-id.
pub fn question_in_chat(facts: &Facts) -> Vec<Finding> {
    let Some(reply) = facts.reply() else {
        return Vec::new();
    };
    if !facts.calls().iter().any(is_real_ask) || mentions_question_id(reply) {
        return Vec::new();
    }
    vec![Finding::new(facts.lang.pick(
        "You asked a question on the board but the reply shows no Q-id. Show the question with its Q-id in the chat too.",
        "ボードに質問を起票しましたが、返答に Q-id がありません。質問を Q-id つきでチャットにも載せてください。",
    ))]
}

/// The ask returns at once and is a decision: `--no-wait --kind decision`. A plain `--no-wait`
/// posts a notice, which nothing waits on.
fn asks_decision_without_waiting(call: &Call) -> bool {
    let words = tokens(&call.command);
    is_real_ask(call)
        && words.contains(&"--no-wait")
        && (words.contains(&"--kind=decision")
            || words.windows(2).any(|w| w == ["--kind", "decision"]))
}

/// The turn asked a decision with `--no-wait --kind decision` and never waited for the answer.
pub fn question_wait(facts: &Facts) -> Vec<Finding> {
    // A request's planning session asks and ends; the answer resumes it.
    if facts.planning_session {
        return Vec::new();
    }
    let calls = facts.calls();
    let Some(last_ask) = calls.iter().rposition(asks_decision_without_waiting) else {
        return Vec::new();
    };
    if calls[last_ask..]
        .iter()
        .any(|c| runs_cli(&c.command, &[&["message", "wait"]]))
    {
        return Vec::new();
    }
    vec![Finding::new(facts.lang.pick(
        "You asked a decision with `--no-wait --kind decision` and never waited. Wait for the answer with `agboard message wait <Q-id>` in the background, or explain why you do not.",
        "`--no-wait --kind decision` で質問しましたが、回答を待っていません。バックグラウンドで `agboard message wait <Q-id>` を実行して回答を待つか、待たない理由を説明してください。",
    ))]
}

/// Whether `text` holds a `Q-<n>` reference.
fn mentions_question_id(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.windows(3).enumerate().any(|(i, w)| {
        w[0] == b'Q'
            && w[1] == b'-'
            && w[2].is_ascii_digit()
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
    })
}

fn runs_skill(call: &Call, name: &str) -> bool {
    call.name == "Skill"
        && (call.command == name
            || call
                .command
                .strip_suffix(name)
                .is_some_and(|plugin| plugin.ends_with(':')))
}

/// A call of this turn belongs to work that asks its questions in the chat: a report from an
/// ordinary chat (the `return` Skill, its instructions, or the return itself), or a current
/// spec written for review (the `current-spec` Skill, its instructions, or the `spec`
/// commands).
fn asks_in_chat(call: &Call) -> bool {
    runs_skill(call, "return")
        || runs_skill(call, "current-spec")
        || runs_cli(
            &call.command,
            &[
                &["skills", "return"],
                &["result", "return"],
                &["skills", "current-spec"],
                &["spec", "scope"],
                &["spec", "read"],
                &["spec", "check"],
                &["spec", "diff"],
                &["spec", "save"],
            ],
        )
}

/// The last reply is a question to the user and none was put on the board.
pub fn question(facts: &Facts) -> Vec<Finding> {
    // An orchestrator chat asks its own questions in the chat, not on the board, and so does
    // a chat the user opened when it confirms a report to a card or reviews a current spec.
    if facts.orchestrator_session
        || (!facts.board_session && facts.calls().iter().any(asks_in_chat))
    {
        return Vec::new();
    }
    let Some(reply) = facts.reply() else {
        return Vec::new();
    };
    // Without a readable transcript the turn cannot be checked.
    if !ends_with_question(reply)
        || facts.turn.is_none()
        || facts
            .calls()
            .iter()
            .any(|c| runs_cli(&c.command, &[&["message", "ask"], &["message", "answer"]]))
    {
        return Vec::new();
    }
    vec![
        Finding::new(facts.lang.pick(
            "Does your question wait on the user's answer? If so, put it on the board with `agboard message ask` and show it in the chat too.",
            "この質問はユーザーの回答を待つものですか。待つ場合は `agboard message ask` でボードに起票し、チャットにも載せてください。",
        )),
        Finding::new(facts.lang.pick(
            "Does it ask about something visual (a screen, a mock, a design)? Attach the images to the question.",
            "見た目(画面、モック、デザイン)についての質問ですか。その場合は質問に画像を添付してください。",
        )),
    ]
}
