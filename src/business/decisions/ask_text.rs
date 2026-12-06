//! The words of `message ask`: an urgent question's reason and the history entry of a question.

use crate::business::decisions::record::Question;
use crate::error::CliError;

/// The reason of an urgent question, trimmed to one line; it is required and at most 500
/// characters.
pub(super) fn urgent_reason(reason: Option<&str>) -> Result<Option<String>, CliError> {
    let Some(reason) = reason else {
        return Ok(None);
    };
    let reason = reason.trim();
    let count = reason.chars().count();
    if count == 0 || count > 500 {
        return Err(CliError::InvalidValue {
            field: "reason".into(),
            reason: "The reason must be 1 to 500 characters.".into(),
        });
    }
    Ok(Some(reason.replace(['\r', '\n'], " ")))
}

/// The task history entry of a question that is open now, in English and in Japanese.
pub(super) fn asked_text(question: &Question, body: &str, options: &str) -> (String, String) {
    let (mut english, mut japanese) = match &question.urgent {
        Some(reason) => (
            format!(
                "Asked an urgent question ({}). Reason: {reason}",
                question.id
            ),
            format!("緊急の質問をしました（{}）。理由: {reason}", question.id),
        ),
        None if question.is_notice() => (
            format!(
                "Posted a notice ({}); work goes on without an answer:",
                question.id
            ),
            format!(
                "通知を出しました（{}）。答えなくても作業は進みます:",
                question.id
            ),
        ),
        None => (
            format!("Asked a question ({}):", question.id),
            format!("質問しました（{}）:", question.id),
        ),
    };
    english.push_str(&format!("\n\n{body}\n\nOptions: {options}"));
    japanese.push_str(&format!("\n\n{body}\n\n選択肢: {options}"));
    (english, japanese)
}
