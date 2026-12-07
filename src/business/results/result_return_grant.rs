//! A person's approval of one report to a card the chat may not write (`result return` from a
//! chat the user opened). The approval is a `result_return` request the person answered with
//! approve. It lets that chat write that report to that card once, and nothing else: no other
//! card, no other words, no run, stop, or change of agent. Every check is made under the project
//! lock, against the files as they are, right before the write.

use chrono::{DateTime, Duration, Utc};

use super::result_return::ReturnInput;
use super::result_return_rules::{report_only_reasons, return_key};
use super::result_text::{clean_key, clean_link, clean_text};
use crate::business::decisions::record::{
    APPROVAL_LIFETIME_SECONDS, APPROVE, ApprovalKind, Message, MessageState, QaIndex, ReportScope,
};
use crate::business::store::ops::{PutRunState, lock_project};
use crate::business::store::{FileStore, reader};
use crate::domain::{Column, ProjectId};
use crate::error::CliError;

/// The approval a chat brings to write its report, and who the chat is. The board compares all
/// of it with the request the person answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnGrant {
    /// The `result_return` request the person approved.
    pub question_id: String,
    /// The SHA-256 digest of the secret the chat keeps.
    pub secret_digest: String,
    pub process_pid: u32,
    pub process_fingerprint: String,
    pub tool: String,
}

/// The words of a return as the board stores them.
pub(super) struct Cleaned {
    pub summary: String,
    pub checked: Option<String>,
    pub link: Option<String>,
    pub key: String,
}

pub(super) fn clean(input: &ReturnInput) -> Result<Cleaned, CliError> {
    let summary = clean_text("summary", &input.summary)?;
    let checked = input
        .checked
        .as_deref()
        .map(|text| clean_text("checked", text))
        .transpose()?;
    let link = input.link.as_deref().map(clean_link).transpose()?;
    let key = match input.key.as_deref() {
        Some(key) => clean_key(key)?,
        None => return_key(&summary, checked.as_deref(), link.as_deref(), input.finish),
    };
    Ok(Cleaned {
        summary,
        checked,
        link,
        key,
    })
}

fn refused(reason: &str) -> CliError {
    CliError::ReturnRefused {
        reason: reason.into(),
    }
}

/// Check `grant` for the report `cleaned` to card `id`. Returns whether the approval lets the
/// report be the final result. Refused when the request is not an approved `result_return`
/// request of this chat (`not_approved`), when the approval ran out (`expired`), or when it was
/// for another card or other words (`changed`).
pub(super) fn check_grant(
    index: &QaIndex,
    grant: &ReturnGrant,
    id: i64,
    cleaned: &Cleaned,
    finish: bool,
    now: DateTime<Utc>,
) -> Result<bool, CliError> {
    let question = match index.find(&grant.question_id) {
        Some(Message::Question(q)) => q,
        _ => return Err(refused("not_approved")),
    };
    let (approval, report) = match &question.approval {
        Some(a) if a.kind == ApprovalKind::ResultReturn => match &a.report {
            Some(report) => (a, report),
            None => return Err(refused("not_approved")),
        },
        _ => return Err(refused("not_approved")),
    };
    let same_chat = approval.secret_digest == grant.secret_digest
        && approval.process_pid == grant.process_pid
        && approval.process_fingerprint == grant.process_fingerprint
        && approval.tool == grant.tool;
    let reply = question.reply.as_ref();
    let approved = question.state() == MessageState::Closed
        && reply.and_then(|r| r.choice.as_deref()) == Some(APPROVE);
    if !same_chat || !approved || approval.refused.is_some() {
        return Err(refused("not_approved"));
    }
    let answered_at = reply.map_or(question.created_at, |r| r.at);
    if now - answered_at >= Duration::seconds(APPROVAL_LIFETIME_SECONDS) {
        return Err(refused("expired"));
    }
    let same_report = report.task_id == id
        && report.key == cleaned.key
        && report.summary == cleaned.summary
        && report.checked == cleaned.checked
        && report.link == cleaned.link
        && report.finish == finish;
    if !same_report {
        return Err(refused("changed"));
    }
    Ok(report.as_final)
}

impl FileStore {
    /// The report a chat asks a person to approve: card `id`, the words as the board would store
    /// them, and whether it would be the final result now. Refused like the return itself for a
    /// card that is Done, a draft, or archived.
    pub fn return_scope(
        &self,
        project: &ProjectId,
        id: i64,
        input: &ReturnInput,
        put_run_state: PutRunState<'_>,
    ) -> Result<ReportScope, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        let cleaned = clean(input)?;
        // A report that could never be written is not put to a person.
        self.return_text(project, &task, &cleaned)?;
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        if task.draft.is_some() {
            return Err(CliError::TaskIsDraft { id });
        }
        if task.task_status == Column::Done {
            return Err(CliError::TaskIsDone { id });
        }
        let mut view = reader::read_task_locked(shared, project, id)?;
        put_run_state(shared, project, std::slice::from_mut(&mut view));
        let index = QaIndex::load(shared, &project_dir)?;
        let as_final =
            report_only_reasons(&view, &index, input, cleaned.checked.is_some()).is_empty();
        Ok(ReportScope {
            task_id: id,
            key: cleaned.key,
            summary: cleaned.summary,
            checked: cleaned.checked,
            link: cleaned.link,
            finish: input.finish,
            as_final,
        })
    }
}
