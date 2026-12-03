//! Recording answers. Several answers are written together, or none is.

use chrono::{DateTime, Utc};

use super::super::{lock_project, stamp};
use super::answer_images::{free_names, place_images, remove_placed};
use super::history_images::qualify_attachment_refs;
use super::read::views_locked;
use super::send::{RequestImage, checked_images};
use super::{broken_file_error, message_change, referrers};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::model::HistoryRecord;
use crate::file_store::qa::{
    self, AnswerVia, Message, MessageState, QaIndex, Question, QuestionView, Reply,
};
use crate::file_store::transaction::{BatchFailure, save_batch_reporting};
use crate::file_store::validate;

/// One answer as a person gives it: a choice, a text, or both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerItem {
    pub question_id: String,
    pub choice_id: Option<String>,
    pub text: Option<String>,
    /// Images stored under the question's `attachments/` folder, checked like the images of a
    /// request.
    pub images: Vec<RequestImage>,
}

fn history_text(question: &Question, reply: &Reply, japanese: bool) -> String {
    let (head, selected, answered, chat) = if japanese {
        (
            "質問に回答しました",
            "選択",
            "回答",
            "チャットで受けた回答です。",
        )
    } else {
        (
            "Answered a question",
            "Selected",
            "Answer",
            "The answer was given in the chat.",
        )
    };
    let mut text = if japanese {
        format!("{head}（{}）:\n\n{}", question.id, question.body)
    } else {
        format!("{head} ({}):\n\n{}", question.id, question.body)
    };
    let label = reply.choice.as_ref().and_then(|id| {
        question
            .choices
            .iter()
            .find(|c| &c.id == id)
            .map(|c| c.label.as_str())
    });
    if let Some(label) = label {
        text.push_str(&format!("\n\n{selected}: {label}"));
    }
    if let Some(body) = &reply.text {
        text.push_str(&format!("\n\n{answered}: {body}"));
    }
    if !reply.images.is_empty() {
        let label = if japanese { "添付画像" } else { "Images" };
        text.push_str(&format!("\n\n{label}: {}", reply.images.join(", ")));
    }
    if reply.via == AnswerVia::Chat {
        text.push_str(&format!("\n\n{chat}"));
    }
    text
}

/// The question as it is after `item` answers it, or the reason it cannot be answered.
fn answered(
    question: &Question,
    item: &AnswerItem,
    image_names: Vec<String>,
    via: AnswerVia,
    at: DateTime<Utc>,
) -> Result<Question, CliError> {
    let text = validate::normalize_answer_text(item.text.as_deref().unwrap_or(""))?;
    let choice = item.choice_id.clone().filter(|c| !c.is_empty());
    if let Some(id) = &choice
        && !question.choices.iter().any(|c| &c.id == id)
    {
        return Err(CliError::ChoiceUnknown {
            question_id: question.id.clone(),
            choice_id: id.clone(),
        });
    }
    // Every answer picks one choice; "other" says the answer is in the note.
    let Some(picked) = &choice else {
        return Err(CliError::InvalidValue {
            field: "choice".into(),
            reason: format!(
                "Choose one of the options of {}; when none fits, choose {} and write a note.",
                question.id,
                validate::OTHER
            ),
        });
    };
    if picked == validate::OTHER && text.is_none() {
        return Err(CliError::InvalidValue {
            field: "text".into(),
            reason: format!(
                "The choice {} of {} needs a note that says the answer.",
                validate::OTHER,
                question.id
            ),
        });
    }
    let mut next = question.clone();
    next.reply = Some(Reply {
        choice,
        text,
        images: image_names,
        via,
        at,
        // An answer from the chat is written by the agent that was told it: it has it already.
        // Nobody waits for the answer to a notice, so no agent has to take it in.
        accepted_at: (via == AnswerVia::Chat || question.is_notice()).then_some(at),
    });
    Ok(next)
}

impl FileStore {
    /// Record the answers of a person. Every answer is checked first; when any question is
    /// unknown, answered before, or withdrawn, nothing is written. The first recorded answer
    /// of a question is final.
    pub fn answer_questions(
        &self,
        project: &ProjectId,
        items: Vec<AnswerItem>,
        via: AnswerVia,
        now: DateTime<Utc>,
    ) -> Result<Vec<QuestionView>, CliError> {
        if items.is_empty() {
            return Err(CliError::InvalidValue {
                field: "answers".into(),
                reason: "Give at least one answer.".into(),
            });
        }
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let index = QaIndex::load(shared, &project_dir)?;
        let at = stamp(now);

        // Every image is checked before anything is written.
        let mut staged: Vec<Vec<(String, &Vec<u8>)>> = Vec::new();
        for item in &items {
            staged.push(checked_images(&item.images)?);
        }
        let mut done = Vec::new();
        let mut withdrawn = Vec::new();
        let mut planned: Vec<(Question, Question)> = Vec::new();
        for (item, files) in items.iter().zip(staged.iter_mut()) {
            if planned.iter().any(|(old, _)| old.id == item.question_id) {
                return Err(CliError::InvalidValue {
                    field: "answers".into(),
                    reason: format!("{} is answered twice.", item.question_id),
                });
            }
            let question = match index.find(&item.question_id) {
                Some(Message::Question(q)) => q,
                Some(Message::Request(_)) => {
                    return Err(CliError::MessageTypeMismatch {
                        id: item.question_id.clone(),
                        expected: "question".into(),
                    });
                }
                None => {
                    return Err(
                        broken_file_error(&index).unwrap_or(CliError::MessageNotFound {
                            id: item.question_id.clone(),
                        }),
                    );
                }
            };
            // The board's own approval API is the only way to approve; no chat or agent can.
            if question.approval.is_some() {
                return Err(CliError::HumanOnly {
                    action: format!("answering the approval request {}", question.id),
                });
            }
            match question.state() {
                MessageState::Closed => done.push(question.id.clone()),
                MessageState::Withdrawn => withdrawn.push(question.id.clone()),
                MessageState::Open => {}
                // Nobody can answer a question that was not shown yet.
                MessageState::Held => {
                    return Err(CliError::MessageNotFound {
                        id: question.id.clone(),
                    });
                }
            }
            let attachments = qa::attachments_dir(&qa::message_dir(&project_dir, &question.id));
            // An answer never replaces an image the question already holds: a clash is renamed.
            free_names(&attachments, files);
            let names = files.iter().map(|(name, _)| name.clone()).collect();
            planned.push((question.clone(), answered(question, item, names, via, at)?));
        }
        if !done.is_empty() {
            return Err(CliError::QuestionAnswered { ids: done });
        }
        if !withdrawn.is_empty() {
            return Err(CliError::QuestionWithdrawn { ids: withdrawn });
        }

        let mut placed = Vec::new();
        if let Err(error) = place_images(&project_dir, &planned, &staged, &mut placed) {
            remove_placed(&placed);
            return Err(error);
        }
        match self.record_answers(shared, project, &project_dir, &planned, at) {
            Ok(ids) => {
                self.apply_gate_answers(project, &project_dir, &planned, at)?;
                let (questions, _) = views_locked(shared, project)?;
                Ok(questions
                    .into_iter()
                    .filter(|q| ids.contains(&q.id))
                    .collect())
            }
            Err(failure) => {
                // A batch past its commit point is kept by recovery, and its replies name the
                // images, so only an uncommitted batch gives them up.
                if !failure.committed {
                    remove_placed(&placed);
                }
                Err(failure.error)
            }
        }
    }

    /// Save the answers and the history of the tasks that refer to them as one batch.
    fn record_answers(
        &self,
        shared: &std::path::Path,
        project: &ProjectId,
        project_dir: &std::path::Path,
        planned: &[(Question, Question)],
        at: DateTime<Utc>,
    ) -> Result<Vec<String>, BatchFailure> {
        let mut changes = Vec::new();
        for (_, next) in planned {
            changes.push(
                message_change(project_dir, &Message::Question(next.clone()), false)
                    .map_err(BatchFailure::before)?,
            );
        }

        let ids: Vec<String> = planned.iter().map(|(q, _)| q.id.clone()).collect();
        for mut referrer in
            referrers(shared, project, project_dir, &ids).map_err(BatchFailure::before)?
        {
            if referrer.task.archived_at.is_some() {
                continue;
            }
            let language = self
                .history_language(project, &referrer.task)
                .map_err(BatchFailure::before)?;
            for (_, next) in planned {
                if !referrer.questions.contains(&next.id) {
                    continue;
                }
                let reply = next.reply.as_ref().expect("an answered question");
                // The history entry has no attachments folder of its own, so the body's
                // images name their question.
                let folder = qa::attachments_dir(&qa::message_dir(project_dir, &next.id));
                let mut shown = next.clone();
                shown.body = qualify_attachment_refs(&next.body, &next.id, |name| {
                    folder.join(name).is_file()
                });
                let english = history_text(&shown, reply, false);
                let japanese = history_text(&shown, reply, true);
                referrer.task.history.push(HistoryRecord {
                    at,
                    by: crate::file_store::writer::by(),
                    reason: language.text(&english, &japanese).to_owned(),
                });
            }
            referrer.task.updated_at = at;
            changes.extend(
                super::super::save::task_pair_changes(
                    shared,
                    project_dir,
                    &referrer.task,
                    Some(&referrer.text),
                )
                .map_err(BatchFailure::before)?,
            );
        }
        save_batch_reporting(project_dir, changes)?;
        Ok(ids)
    }
}
