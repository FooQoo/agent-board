//! The final-result gate: an AI card with unmet acceptance conditions does not take a final
//! result. The result is held in `task.json` (`heldFinal`), a question with three choices is
//! filed for the person, and the agent gets `final_result_held`. The person's answer decides
//! what happens (`final_gate_answer`).
//!
//! Only an AI card in Todo or Doing is gated. A Done card taking its first late final result,
//! a publication record, and a progress result are not.

use std::path::Path;

use chrono::{DateTime, Utc};

use super::super::super::FileStore;
use super::super::super::frontmatter::AcceptanceItem;
use super::super::super::history::{ParseMode, parse_task};
use super::super::super::model::{Choice, HeldFinal, TaskFile};
use super::super::super::qa::{MessageState, QaIndex};
use super::super::super::{io, layout, reader};
use super::super::{lock_project, save_task};
use super::result_record::{remove_files, store_images};
use crate::domain::{Actor, Assignee, AttachmentInput, Column, ProjectId};
use crate::error::CliError;
use crate::file_store::{AskInput, AskQuestion};

/// The choice that removes the unmet conditions and completes the card.
pub(super) const REMOVE: &str = "remove";
/// The choice that lets the agent keep working.
const CONTINUE: &str = "continue";
/// The choice that stops the run.
pub(super) const STOP: &str = "stop";

/// The cleaned fields of the result that would have been saved.
pub(super) struct Candidate<'a> {
    pub title: &'a str,
    pub summary: &'a str,
    pub link: Option<&'a str>,
    pub key: &'a str,
    pub plan: Option<&'a str>,
}

/// The acceptance conditions of the card that are not met, from its TASK.md. A TASK.md whose
/// conditions cannot be read has none to list.
pub(super) fn unmet_conditions(
    shared: &Path,
    project_dir: &Path,
    id: i64,
) -> Result<Vec<AcceptanceItem>, CliError> {
    let md_path = layout::task_md(&layout::task_dir(project_dir, id));
    let label = layout::shared_label(shared, &md_path);
    let parsed = parse_task(&io::read_text(&md_path, &label)?, ParseMode::Stored);
    if !parsed.acceptance_defects.is_empty() {
        return Ok(Vec::new());
    }
    Ok(parsed.acceptance.into_iter().filter(|i| !i.done).collect())
}

fn question_is_open(shared: &Path, project_dir: &Path, question: &str) -> Result<bool, CliError> {
    let index = QaIndex::load(shared, project_dir)?;
    Ok(index
        .question(question)
        .is_some_and(|q| matches!(q.state(), MessageState::Open | MessageState::Held)))
}

/// The error of a held result. An empty `question_id` asks the caller to file the question
/// once it has released the lock.
fn held(id: i64, question_id: &str, unmet: Vec<String>) -> CliError {
    CliError::FinalResultHeld {
        id,
        question_id: question_id.to_owned(),
        unmet,
    }
}

/// Hold the final result when the card has unmet conditions, as `FinalResultHeld`; otherwise
/// drop a held record that no longer applies and let the caller record the result.
///
/// An open question of an earlier held attempt is answered with the same error and no new
/// question. The images of the delivery are stored as ordinary attachments at once; they stay
/// attached whatever the person answers.
pub(super) fn hold_if_unmet(
    shared: &Path,
    project_dir: &Path,
    task: &mut TaskFile,
    candidate: Candidate<'_>,
    images: &[AttachmentInput],
    at: DateTime<Utc>,
) -> Result<(), CliError> {
    if task.assignee != Assignee::Ai || !matches!(task.task_status, Column::Todo | Column::Doing) {
        return Ok(());
    }
    let unmet: Vec<String> = unmet_conditions(shared, project_dir, task.id)?
        .into_iter()
        .map(|item| item.id)
        .collect();
    if unmet.is_empty() {
        task.held_final = None;
        return Ok(());
    }
    if let Some(earlier) = &task.held_final {
        match &earlier.question_id {
            None => return Err(held(task.id, "", earlier.unmet.clone())),
            Some(question) if question_is_open(shared, project_dir, question)? => {
                return Err(held(task.id, question, earlier.unmet.clone()));
            }
            Some(_) => {}
        }
    }
    let (attachments, written) = store_images(shared, project_dir, task, images, at)?;
    task.held_final = Some(HeldFinal {
        question_id: None,
        title: candidate.title.to_owned(),
        summary: candidate.summary.to_owned(),
        link: candidate.link.map(str::to_owned),
        key: candidate.key.to_owned(),
        plan: candidate.plan.map(str::to_owned),
        attachment_ids: attachments.iter().map(|a| a.id.clone()).collect(),
        unmet: unmet.clone(),
        at,
    });
    task.updated_at = at;
    if let Err(error) = save_task(shared, project_dir, task) {
        remove_files(written);
        return Err(error);
    }
    Err(held(task.id, "", unmet))
}

/// The open question of a held final result whose conditions are all met now, so the agent's
/// new attempt makes it moot. The caller holds the project lock.
pub(super) fn stale_question(
    shared: &Path,
    project: &ProjectId,
    project_dir: &Path,
    id: i64,
) -> Option<String> {
    let task = reader::read_task_strict(shared, project, id).ok()?;
    let question = task.held_final?.question_id?;
    let open = question_is_open(shared, project_dir, &question).ok()?;
    let met = unmet_conditions(shared, project_dir, id).ok()?.is_empty();
    (open && met).then_some(question)
}

/// The three choices of the question, in the order they are shown.
fn choices() -> Vec<Choice> {
    [
        (REMOVE, "Remove the unmet conditions and complete the card"),
        (CONTINUE, "Let the agent keep working"),
        (STOP, "Stop the run"),
    ]
    .into_iter()
    .map(|(id, label)| Choice {
        id: id.to_owned(),
        label: label.to_owned(),
    })
    .collect()
}

fn question_body(unmet: &[AcceptanceItem], ids: &[String]) -> String {
    let mut body = String::from(
        "The agent tried to finish this card with a final result, but some acceptance conditions are not met. The final result is held and is not recorded yet.\n\nUnmet conditions:\n\n",
    );
    if unmet.is_empty() {
        for id in ids {
            body.push_str(&format!("- {id}\n"));
        }
    }
    for item in unmet {
        body.push_str(&format!("- {}: {}\n", item.id, item.text));
    }
    body.push_str("\nWhat should happen next?");
    body.chars().take(4_900).collect()
}

impl FileStore {
    /// File the question of a held final result and return `FinalResultHeld` naming it; any
    /// other error is returned as it is. Called after the project lock was released.
    pub(super) fn held_after_filing(
        &self,
        project: &ProjectId,
        id: i64,
        now: DateTime<Utc>,
    ) -> CliError {
        self.file_gate_question(project, id, now)
            .unwrap_or_else(|error| error)
    }

    fn file_gate_question(
        &self,
        project: &ProjectId,
        id: i64,
        now: DateTime<Utc>,
    ) -> Result<CliError, CliError> {
        let shared = self.shared_dir();
        let (project_dir, lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        let Some(earlier) = task.held_final else {
            return Err(CliError::TaskNotFound { id });
        };
        if let Some(question) = &earlier.question_id {
            return Ok(held(id, question, earlier.unmet));
        }
        let unmet = unmet_conditions(shared, &project_dir, id)?;
        drop(lock);
        let filed = self.ask_questions(
            project,
            AskInput {
                actor: Actor::Ai,
                brainstorm: None,
                held: false,
                kind: crate::file_store::qa::QuestionKind::Decision,
                urgent: None,
                questions: vec![AskQuestion {
                    body: question_body(&unmet, &earlier.unmet),
                    choices: choices(),
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: Vec::new(),
                }],
                tasks: vec![id],
            },
            now,
        )?;
        let question = filed.first().map(|q| q.id.clone()).unwrap_or_default();

        let (project_dir, lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        let other = match task.held_final.as_mut() {
            Some(current) if current.question_id.is_none() => {
                current.question_id = Some(question.clone());
                save_task(shared, &project_dir, &task)?;
                None
            }
            Some(current) => current.question_id.clone(),
            None => None,
        };
        drop(lock);
        match other {
            Some(other) => {
                // A concurrent attempt filed its question first; this one is moot.
                let _ = self.withdraw_message(project, &question, Actor::Ai, now);
                Ok(held(id, &other, earlier.unmet))
            }
            None => Ok(held(id, &question, earlier.unmet)),
        }
    }
}
