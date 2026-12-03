//! Asking and answering project questions in tests.
#![allow(dead_code)]

use board_core::domain::{Actor, ProjectId};
use board_core::file_store::model::Choice;
use board_core::file_store::qa::{AnswerVia, Question};
use board_core::file_store::{AnswerItem, AskInput, AskQuestion, FileStore};

/// Every question needs choices; a test that only needs a question gets these two.
pub const PLAIN: &[(&str, &str)] = &[("a", "Plan A"), ("b", "Plan B")];

/// The choices of `pairs`, or `PLAIN` when there are none. The board adds `other` last.
pub fn choices(pairs: &[(&str, &str)]) -> Vec<Choice> {
    let pairs = if pairs.is_empty() { PLAIN } else { pairs };
    pairs
        .iter()
        .map(|(id, label)| Choice {
            id: (*id).into(),
            label: (*label).into(),
        })
        .collect()
}

/// One question with the given choices, asked by the AI for `tasks`.
pub fn ask(
    store: &FileStore,
    project: &ProjectId,
    tasks: &[i64],
    body: &str,
    options: &[(&str, &str)],
) -> Question {
    store
        .ask_questions(
            project,
            AskInput {
                held: false,
                urgent: None,
                kind: board_core::file_store::qa::QuestionKind::Decision,
                actor: Actor::Ai,
                questions: vec![AskQuestion {
                    body: body.into(),
                    choices: choices(options),
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: Vec::new(),
                }],
                tasks: tasks.to_vec(),
            },
            chrono::Utc::now(),
        )
        .unwrap()
        .remove(0)
}

/// A person's answer through the command line.
pub fn answer(
    store: &FileStore,
    project: &ProjectId,
    id: &str,
    choice: Option<&str>,
    text: Option<&str>,
) {
    store
        .answer_questions(
            project,
            vec![AnswerItem {
                question_id: id.into(),
                choice_id: choice.map(str::to_string),
                text: text.map(str::to_string),
                images: Vec::new(),
            }],
            AnswerVia::Cli,
            chrono::Utc::now(),
        )
        .unwrap();
}

/// One question with the given choices, asked by the AI for one task.
pub fn ask_choices(
    store: &FileStore,
    project: &ProjectId,
    task: i64,
    body: &str,
    choices: Vec<Choice>,
) -> Question {
    store
        .ask_questions(
            project,
            AskInput {
                held: false,
                urgent: None,
                kind: board_core::file_store::qa::QuestionKind::Decision,
                actor: Actor::Ai,
                questions: vec![AskQuestion {
                    body: body.into(),
                    choices: if choices.is_empty() {
                        self::choices(PLAIN)
                    } else {
                        choices
                    },
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: Vec::new(),
                }],
                tasks: vec![task],
            },
            chrono::Utc::now(),
        )
        .unwrap()
        .remove(0)
}
