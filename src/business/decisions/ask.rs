//! Asking questions: one file for each, their IDs, and the tasks that wait on them.

use chrono::{DateTime, Utc};

use super::ask_kind::choices_for;
use super::ask_text::{asked_text, urgent_reason};
use super::history_images::qualify_attachment_refs;
use super::send::{RequestImage, checked_images, stage_images};
use super::{message_change, options_line};
use crate::business::decisions::record::{
    self, MAX_QUESTIONS, Message, Question, QuestionKind, question_defect,
};
use crate::business::store::FileStore;
use crate::business::store::frontmatter::compose_questions;
use crate::business::store::history::{ParseMode, parse_task};
use crate::business::store::model::{Choice, HistoryRecord};
use crate::business::store::ops::save::save_changes;
use crate::business::store::ops::{
    HistoryKind, Transition, lock_project, save_project, stamp, transition_event,
};
use crate::business::store::{io, layout, reader, validate};
use crate::domain::{Actor, ProjectId, RunState};
use crate::error::CliError;
use crate::foundation::lang::Lang;
use crate::foundation::lang::saved_lang;

/// One question as an agent asks it.
#[derive(Debug, Clone)]
pub struct AskQuestion {
    pub body: String,
    /// Empty for a question answered in words; otherwise 2 to 10.
    pub choices: Vec<Choice>,
    pub recommended_choice_id: Option<String>,
    /// Tasks that wait on this question only.
    pub tasks: Vec<i64>,
    /// Images stored under the question's `attachments/` folder; the body shows them as
    /// `![](attachments/<name>)`.
    pub images: Vec<RequestImage>,
}

/// The questions one `ask` registers; each becomes its own file.
#[derive(Debug, Clone)]
pub struct AskInput {
    pub actor: Actor,
    /// Sleep mode: store the questions as held. A held question is not shown to the person,
    /// no task waits on it, and a running task is not paused; it is released when sleep ends.
    pub held: bool,
    /// `message ask --urgent --reason`: the reason the question must reach the person even in
    /// sleep mode. The question is stored with it and shown with a mark.
    pub urgent: Option<String>,
    /// Whether the questions wait for an answer (`Decision`) or only tell the person what the
    /// agent decided and went on with (`Notice`). A notice pauses no task.
    pub kind: QuestionKind,
    pub questions: Vec<AskQuestion>,
    /// Tasks that wait on every question.
    pub tasks: Vec<i64>,
}

fn invalid(field: impl Into<String>, reason: impl Into<String>) -> CliError {
    CliError::InvalidValue {
        field: field.into(),
        reason: reason.into(),
    }
}

/// Check and normalize the questions before anything is read or written.
fn normalize(input: &AskInput, lang: Lang) -> Result<Vec<Question>, CliError> {
    if input.actor != Actor::Ai {
        return Err(CliError::AiOnly {
            action: "asking a question".into(),
        });
    }
    if !(1..=MAX_QUESTIONS).contains(&input.questions.len()) {
        return Err(invalid("questions", "Ask 1 to 20 questions at a time."));
    }
    let mut out = Vec::new();
    for (index, asked) in input.questions.iter().enumerate() {
        let mut tasks: Vec<i64> = input.tasks.iter().chain(&asked.tasks).copied().collect();
        tasks.sort_unstable();
        tasks.dedup();
        let (choices, recommended) = choices_for(
            input.kind,
            &asked.choices,
            asked.recommended_choice_id.clone(),
            lang,
        )?;
        let question = Question {
            id: String::new(),
            body: validate::normalize_question(&asked.body)?,
            tasks,
            choices,
            recommended,
            reply: None,
            withdrawn_at: None,
            held_at: None,
            created_at: chrono::DateTime::<Utc>::UNIX_EPOCH,
            urgent: urgent_reason(input.urgent.as_deref())?,
            approval: None,
            kind: input.kind,
            request_id: None,
        };
        if let Some(d) = question_defect(&question) {
            return Err(invalid(format!("questions[{index}].{}", d.field), d.reason));
        }
        out.push(question);
    }
    Ok(out)
}

impl FileStore {
    /// Ask questions: number them, publish a `QA.md` for each, and add the questions to the
    /// `questions` of the tasks named. Every file is written, or none.
    pub fn ask_questions(
        &self,
        project: &ProjectId,
        input: AskInput,
        now: DateTime<Utc>,
    ) -> Result<Vec<Question>, CliError> {
        let mut questions = normalize(&input, saved_lang(self.shared_dir()))?;
        let staged_images = input
            .questions
            .iter()
            .enumerate()
            .map(|(index, asked)| {
                checked_images(&asked.images).map_err(|error| match error {
                    CliError::InvalidValue { field, reason } => {
                        invalid(format!("questions[{index}].{field}"), reason)
                    }
                    other => other,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;

        // Which tasks wait on which question, in ID order.
        let mut per_task: Vec<(i64, Vec<usize>)> = Vec::new();
        for (index, asked) in input.questions.iter().enumerate() {
            for id in input.tasks.iter().chain(&asked.tasks) {
                match per_task.iter_mut().find(|(task, _)| task == id) {
                    Some((_, list)) if list.contains(&index) => {}
                    Some((_, list)) => list.push(index),
                    None => per_task.push((*id, vec![index])),
                }
            }
        }
        per_task.sort_by_key(|(id, _)| *id);
        let mut tasks = Vec::new();
        for (id, _) in &per_task {
            let task = reader::read_task_strict(shared, project, *id)?;
            if task.archived_at.is_some() {
                return Err(CliError::TaskArchived { id: *id });
            }
            if task.draft == Some(crate::domain::Draft::Human) {
                return Err(CliError::TaskIsDraft { id: *id });
            }
            crate::domain::ensure_ai_task_not_done(task.id, task.task_status, input.actor)?;
            crate::business::store::ops::assignment::check_session_write_without_touch(
                shared,
                &project_dir,
                None,
                &task,
            )?;
            tasks.push(task);
        }

        // Refresh connection activity only after every target has passed authorization. A
        // later refusal must leave both the board files and connection metadata untouched.
        for task in &tasks {
            crate::business::store::ops::assignment::ensure_session_may_write(
                shared,
                &project_dir,
                task,
            )?;
        }

        // Numbers are reserved before the files are written, as task numbers are.
        let mut project_file = reader::read_project_file(shared, project)?;
        let first = project_file.next_question_id;
        project_file.next_question_id = first
            .checked_add(questions.len() as i64)
            .ok_or_else(|| io::write_error("project.json", "The question number overflowed."))?;
        save_project(shared, &project_dir, &project_file)?;
        for (offset, question) in questions.iter_mut().enumerate() {
            question.id = format!("Q-{}", first + offset as i64);
        }
        // A question of a request's planning session is that request's; its answer resumes it.
        let request =
            crate::business::store::ops::assignment::session_request_locked(shared, &project_dir);
        let at = stamp(now);
        for question in &mut questions {
            question.request_id = request.clone();
            question.created_at = at;
            if input.held {
                question.held_at = Some(at);
            }
        }
        let mut changes = questions
            .iter()
            .map(|q| message_change(&project_dir, &Message::Question(q.clone()), true))
            .collect::<Result<Vec<_>, _>>()?;
        for (mut task, (_, indices)) in tasks.into_iter().zip(&per_task) {
            let text = reader::read_body(shared, project, task.id)?;
            let parsed = parse_task(&text, ParseMode::Stored);
            let label = layout::shared_label(
                shared,
                &layout::task_md(&layout::task_dir(&project_dir, task.id)),
            );
            if let Some(d) = parsed.questions_defects.first() {
                return Err(CliError::FileInvalid {
                    file: label,
                    field: d.field.clone(),
                    reason: d.reason.clone(),
                });
            }
            let mut ids = parsed.questions.clone();
            let language = self.history_language(project, &task)?;
            for index in indices {
                let question = &questions[*index];
                if !ids.contains(&question.id) {
                    ids.push(question.id.clone());
                }
                if input.held {
                    continue;
                }
                let options = options_line(&question.choices);
                let body = qualify_attachment_refs(&question.body, &question.id, |name| {
                    staged_images[*index]
                        .iter()
                        .any(|(stored, _)| stored == name)
                });
                let (english, japanese) = asked_text(question, &body, &options);
                task.history.push(HistoryRecord {
                    at,
                    by: crate::business::store::writer::by(),
                    reason: language.text(&english, &japanese).to_owned(),
                });
            }
            // A notice is linked to the card, but the card does not wait on it.
            let waiting_on: Vec<&str> = indices
                .iter()
                .filter(|i| !questions[**i].is_notice())
                .map(|i| questions[*i].id.as_str())
                .collect();
            if !input.held && task.agent_status == RunState::Running && !waiting_on.is_empty() {
                let listed = waiting_on.join(", ");
                let english = format!("Waiting for the answers to {listed}.");
                let japanese = format!("{listed} の回答を待ちます。");
                task.history.push(transition_event(Transition {
                    language,
                    kind: HistoryKind::Agent,
                    reason: Some(language.text(&english, &japanese)),
                    from_task: Some(task.task_status),
                    to_task: task.task_status,
                    from_agent: Some(RunState::Running),
                    to_agent: RunState::Paused,
                    at,
                })?);
                task.agent_status = RunState::Paused;
                task.agent_status_changed_at = at;
            }
            task.updated_at = at;
            let composed = compose_questions(&text, &ids).map_err(|d| CliError::FileInvalid {
                file: label,
                field: d.field,
                reason: d.reason,
            })?;
            changes.extend(crate::business::store::ops::save::task_pair_changes(
                shared,
                &project_dir,
                &task,
                Some(&composed),
            )?);
        }
        let staging = stage_images(&project_dir, &staged_images)?;
        if let Err(error) = save_changes(&project_dir, changes) {
            if let Some(dir) = &staging {
                let _ = std::fs::remove_dir_all(dir);
            }
            return Err(error);
        }
        if let Some(dir) = staging {
            // The question files are in place; each image folder now moves under its question
            // with one rename.
            let placed = (|| -> Result<(), CliError> {
                for (index, question) in questions.iter().enumerate() {
                    let from = dir.join(index.to_string());
                    if from.is_dir() {
                        let target = record::attachments_dir(&record::message_dir(
                            &project_dir,
                            &question.id,
                        ));
                        std::fs::rename(&from, &target)
                            .map_err(|e| io::write_error("attachments", e))?;
                    }
                }
                Ok(())
            })();
            let _ = std::fs::remove_dir_all(&dir);
            placed?;
        }
        Ok(questions)
    }
}
