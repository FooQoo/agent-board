//! Writes of messages: asking, answering, sending and accepting requests, withdrawing, and the
//! task references.
//!
//! Each write takes the project lock, reads the latest message files and tasks, and saves the
//! message files and the TASK.md pairs it changes as one batch, so either every file changes
//! or none does. The readable record goes to the history of the tasks that refer to a question.

mod accept;
mod accept_guard;
mod accept_history;
mod ack;
mod answer;
mod answer_images;
mod approval;
mod ask;
mod ask_kind;
mod ask_text;
mod deliver;
mod history_images;
mod link;
pub mod message;
mod note_route;
mod notice;
mod plan;
mod read;
pub mod record;
mod release;
mod send;
mod withdraw;

pub use accept::Accepted;
pub use answer::AnswerItem;
pub use approval::FiledApproval;
pub use ask::{AskInput, AskQuestion};
pub use send::{RequestImage, SendRequestInput};

use std::path::Path;

use self::record::{Message, QaIndex, render_message};
use crate::business::store::history::{ParseMode, parse_task};
use crate::business::store::io;
use crate::business::store::model::{Choice, TaskFile};
use crate::business::store::ops::save::FileChange;
use crate::business::store::records::Kind;
use crate::business::store::{layout, reader};
use crate::domain::ProjectId;
use crate::error::CliError;

/// The bytes of a message file as it is stored.
fn message_bytes(message: &Message) -> Result<Vec<u8>, CliError> {
    let id = message.id();
    render_message(message)
        .map(String::into_bytes)
        .map_err(|d| io::write_error(&format!("qa/{id}/QA.md"), d.reason))
}

/// The change that writes `message`, from the bytes it has now (`None` when it is new).
pub(in crate::business) fn message_change(
    project_dir: &Path,
    message: &Message,
    is_new: bool,
) -> Result<FileChange, CliError> {
    let target = record::message_relative(message.id());
    let old = if is_new {
        None
    } else {
        let id = message.id();
        let missing = || io::read_error(&target.to_string_lossy(), "the message is missing");
        Some(
            crate::business::store::records::doc(project_dir, Kind::Message, id)?
                .ok_or_else(missing)?,
        )
    };
    Ok(FileChange {
        target,
        old,
        new: Some(message_bytes(message)?),
    })
}

/// A choice list as one history line: `id: label; id: label`.
fn options_line(choices: &[Choice]) -> String {
    choices
        .iter()
        .map(|choice| format!("{}: {}", choice.id, choice.label))
        .collect::<Vec<_>>()
        .join("; ")
}

/// A task that refers to questions, with its TASK.md text.
struct Referrer {
    task: TaskFile,
    text: String,
    questions: Vec<String>,
}

/// Every readable task whose `questions` name one of `ids`. A task that cannot be read is
/// left out: its record cannot be written, and the answer does not depend on it.
fn referrers(
    shared: &Path,
    project: &ProjectId,
    project_dir: &Path,
    ids: &[String],
) -> Result<Vec<Referrer>, CliError> {
    let mut found = Vec::new();
    for task_id in reader::task_ids(project_dir)? {
        let Ok(task) = reader::read_task_strict(shared, project, task_id) else {
            continue;
        };
        let Ok(text) = reader::read_body(shared, project, task_id) else {
            continue;
        };
        let parsed = parse_task(&text, ParseMode::Stored);
        if !parsed.history_defects.is_empty() {
            continue;
        }
        if parsed.questions.iter().any(|q| ids.contains(q)) {
            found.push(Referrer {
                questions: parsed.questions,
                task,
                text,
            });
        }
    }
    Ok(found)
}

/// Whether the task waits for a person, read from the latest files under the lock.
pub(in crate::business) fn task_waits(
    shared: &Path,
    project: &ProjectId,
    task_id: i64,
) -> Result<bool, CliError> {
    let project_dir = layout::project_dir(shared, project);
    let text = reader::read_body(shared, project, task_id)?;
    let (ids, error) = match crate::business::store::frontmatter::questions_of(&text) {
        Ok(ids) => (ids, false),
        Err(_) => (Vec::new(), true),
    };
    if ids.is_empty() && !error {
        return Ok(false);
    }
    Ok(QaIndex::load(shared, &project_dir)?.is_waiting(&ids, error))
}

/// The defect of a broken message file, as the error a write reports.
fn broken_file_error(index: &QaIndex) -> Option<CliError> {
    index.problems.first().map(|p| CliError::FileInvalid {
        file: p.file.clone(),
        field: p.field.clone(),
        reason: p.reason.clone(),
    })
}
