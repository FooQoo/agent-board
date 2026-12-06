//! Reading the JSON and the limits that `message` takes on the command line.

use std::io::Read;
use std::path::PathBuf;

use serde::Deserialize;

use crate::business::decisions::record::QuestionKind;
use crate::business::decisions::{AskInput, AskQuestion, RequestImage};
use crate::business::store::model::Choice;
use crate::cli::args::QuestionKindArg;
use crate::domain::Actor;
use crate::error::{CliError, FileAction};

/// The default wait, in seconds.
pub(super) const DEFAULT_TIMEOUT: u64 = 600;
/// The longest wait, in seconds: a day.
const MAX_TIMEOUT: u64 = 86_400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuestionsJson {
    questions: Vec<QuestionJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct QuestionJson {
    body: String,
    #[serde(default)]
    choices: Vec<Choice>,
    #[serde(default)]
    recommended_choice_id: Option<String>,
    #[serde(default)]
    tasks: Vec<i64>,
    /// Paths of image files to attach, shown in the body as `![](attachments/<name>)`.
    #[serde(default)]
    images: Vec<PathBuf>,
}

/// The value itself, or standard input when the value is `-`.
pub(super) fn text_of(value: &str) -> Result<String, CliError> {
    if value != "-" {
        return Ok(value.to_string());
    }
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| CliError::FileError {
            action: FileAction::Read,
            file: "standard input".into(),
            reason: e.to_string(),
        })?;
    Ok(text)
}

/// An image file named in a question's `images`, stored under its own file name.
fn read_image(path: &std::path::Path) -> Result<RequestImage, CliError> {
    let bytes = std::fs::read(path).map_err(|e| CliError::FileError {
        action: FileAction::Read,
        file: path.display().to_string(),
        reason: e.to_string(),
    })?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| CliError::InvalidValue {
            field: "images".into(),
            reason: "Each image needs a file path.".into(),
        })?;
    Ok(RequestImage { name, bytes })
}

/// The questions of `--questions-json` and the tasks of `--task`.
pub(super) fn ask_input(value: &str, actor: Actor, tasks: &[i64]) -> Result<AskInput, CliError> {
    let text = text_of(value)?;
    let parsed: QuestionsJson =
        serde_json::from_str(&text).map_err(|e| CliError::InvalidValue {
            field: "questions-json".into(),
            reason: format!(
                "The questions must be JSON with 1 to 20 questions, each with a body and, if it has choices, 2 to 10 of them: {e}."
            ),
        })?;
    Ok(AskInput {
        held: false,
        urgent: None,
        kind: QuestionKind::Decision,
        actor,
        tasks: tasks.to_vec(),
        questions: parsed
            .questions
            .into_iter()
            .map(|q| {
                Ok(AskQuestion {
                    body: q.body,
                    choices: q.choices,
                    recommended_choice_id: q.recommended_choice_id,
                    tasks: q.tasks,
                    images: q
                        .images
                        .iter()
                        .map(|path| read_image(path))
                        .collect::<Result<Vec<_>, _>>()?,
                })
            })
            .collect::<Result<Vec<_>, CliError>>()?,
    })
}

/// `--kind`: a plain `--no-wait` posts a notice, a waiting ask is a decision, and
/// `--no-wait --kind decision` asks now and waits later. A notice is never waited for.
pub(super) fn question_kind(
    kind: Option<QuestionKindArg>,
    no_wait: bool,
) -> Result<QuestionKind, CliError> {
    match (kind, no_wait) {
        (Some(QuestionKindArg::Notice), false) => Err(CliError::InvalidValue {
            field: "kind".into(),
            reason: "A notice is never waited for; add --no-wait.".into(),
        }),
        (Some(QuestionKindArg::Notice) | None, true) => Ok(QuestionKind::Notice),
        (Some(QuestionKindArg::Decision), _) | (None, false) => Ok(QuestionKind::Decision),
    }
}

/// `--urgent` and `--reason` go together: the reason is what the person reads.
pub(super) fn urgent_reason(
    urgent: bool,
    reason: Option<&str>,
) -> Result<Option<String>, CliError> {
    match (urgent, reason) {
        (false, None) => Ok(None),
        (true, Some(reason)) => Ok(Some(reason.to_owned())),
        (true, None) => Err(CliError::InvalidValue {
            field: "reason".into(),
            reason: "--urgent needs --reason \"<why the question cannot wait>\".".into(),
        }),
        (false, Some(_)) => Err(CliError::InvalidValue {
            field: "urgent".into(),
            reason: "--reason is only for an urgent question; add --urgent.".into(),
        }),
    }
}

/// `--timeout`: seconds from 1 to 86400, or `none` for no limit. The default is 600.
pub(super) fn timeout(value: Option<&str>) -> Result<Option<u64>, CliError> {
    match value {
        None => Ok(Some(DEFAULT_TIMEOUT)),
        Some("none") => Ok(None),
        Some(raw) => match raw.parse::<u64>() {
            Ok(seconds) if (1..=MAX_TIMEOUT).contains(&seconds) => Ok(Some(seconds)),
            _ => Err(CliError::InvalidValue {
                field: "timeout".into(),
                reason: format!(
                    "--timeout is a number of seconds from 1 to {MAX_TIMEOUT}, or none."
                ),
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_wait_posts_a_notice_unless_a_decision_is_asked_for() {
        assert_eq!(question_kind(None, true).unwrap(), QuestionKind::Notice);
        assert_eq!(question_kind(None, false).unwrap(), QuestionKind::Decision);
        let decision = Some(QuestionKindArg::Decision);
        assert_eq!(
            question_kind(decision, true).unwrap(),
            QuestionKind::Decision
        );
        assert!(question_kind(Some(QuestionKindArg::Notice), false).is_err());
    }

    #[test]
    fn timeout_takes_seconds_or_none() {
        assert_eq!(timeout(None).unwrap(), Some(600));
        assert_eq!(timeout(Some("none")).unwrap(), None);
        assert_eq!(timeout(Some("30")).unwrap(), Some(30));
        assert!(timeout(Some("0")).is_err());
        assert!(timeout(Some("86401")).is_err());
    }

    #[test]
    fn questions_take_a_body_and_optional_choices_and_tasks() {
        let input = ask_input(
            r#"{"questions":[{"body":"Q?","choices":[{"id":"a","label":"A"},{"id":"b","label":"B"}],"tasks":[3]},{"body":"Why?"}]}"#,
            Actor::Ai,
            &[1],
        )
        .unwrap();
        assert_eq!(input.questions.len(), 2);
        assert_eq!(input.questions[0].tasks, vec![3]);
        assert!(input.questions[1].choices.is_empty());
        assert_eq!(input.tasks, vec![1]);
    }

    #[test]
    fn the_old_question_keys_are_refused() {
        for json in [
            r#"{"questions":[{"question":"Q?"}]}"#,
            r#"{"questions":[{"body":"Q?","kind":"plan"}]}"#,
            r#"{"questions":[{"body":"Q?","approvingChoiceIds":["a"]}]}"#,
        ] {
            assert!(ask_input(json, Actor::Ai, &[]).is_err(), "{json}");
        }
    }
}
