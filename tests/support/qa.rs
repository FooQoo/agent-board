//! Asking and answering project questions in tests.
#![allow(dead_code)]

use board_core::business::decisions::record::{AnswerVia, Question};
use board_core::business::decisions::{AnswerItem, AskInput, AskQuestion};
use board_core::business::store::FileStore;
use board_core::business::store::model::Choice;
use board_core::domain::{Actor, ProjectId};

pub fn choices(pairs: &[(&str, &str)]) -> Vec<Choice> {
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
                kind: board_core::business::decisions::record::QuestionKind::Decision,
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
                kind: board_core::business::decisions::record::QuestionKind::Decision,
                actor: Actor::Ai,
                questions: vec![AskQuestion {
                    body: body.into(),
                    choices,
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
