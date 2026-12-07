//! Requests to make a chat an orchestrator: a typed question the board writes, so a chat cannot
//! word it, and that only a person answers.

use chrono::{DateTime, Utc};

use super::message_change;
use super::record::{
    self, Approval, ApprovalKind, MAX_OPEN_APPROVALS, Message, QaIndex, Question, approval_choices, body_of,
    question_defect, urgent_reason,
};
use crate::business::store::FileStore;
use crate::business::store::ops::save::save_changes;
use crate::business::store::ops::{lock_project, save_project, stamp};
use crate::business::store::{io, reader};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::foundation::lang::saved_lang;

/// A request as the board holds it after `file_orchestrator_request`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiledApproval {
    pub question: Question,
    /// The session already had an open request, which is returned instead of a new one.
    pub existing: bool,
}

/// Whether `open` comes from the same chat as `approval`: the same process (its id and start
/// fingerprint) and the same tool. The session key comes from the chat's environment, so it
/// never decides which request is whose.
fn same_chat(open: &Approval, approval: &Approval) -> bool {
    open.process_pid == approval.process_pid
        && open.process_fingerprint == approval.process_fingerprint
        && open.tool == approval.tool
}

/// Whether `open` is the request `approval` asks again: the same chat, the same kind, and for a
/// report the same report and the same secret.
fn same_request(open: &Approval, approval: &Approval) -> bool {
    same_chat(open, approval)
        && open.kind == approval.kind
        && open.report == approval.report
        && (approval.kind == ApprovalKind::Orchestrator
            || open.secret_digest == approval.secret_digest)
}

impl FileStore {
    /// File the request of a session to become an orchestrator; see
    /// [`file_approval_request`](Self::file_approval_request).
    pub fn file_orchestrator_request(
        &self,
        project: &ProjectId,
        approval: Approval,
        now: DateTime<Utc>,
    ) -> Result<FiledApproval, CliError> {
        self.file_approval_request(project, approval, now)
    }

    /// File the request of a session. The question is always urgent, so sleep mode never holds
    /// it, and has the two choices approve and deny. A session has one open request of a kind:
    /// asking again returns it, and a report it no longer sends is withdrawn. A project holds at
    /// most three open requests. An `approval` that says it was `refused` is stored withdrawn,
    /// so it is never shown, and is not counted. A `result_return` request names a card that
    /// exists, and the board writes the card's title into the question.
    pub fn file_approval_request(
        &self,
        project: &ProjectId,
        approval: Approval,
        now: DateTime<Utc>,
    ) -> Result<FiledApproval, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let title = match &approval.report {
            Some(report) => reader::read_task_strict(shared, project, report.task_id)?.title,
            None => String::new(),
        };
        let mut changes = Vec::new();
        if approval.refused.is_none() {
            let index = QaIndex::load(shared, &project_dir)?;
            let mut open: Vec<&Question> = index
                .questions()
                .filter(|q| q.approval_pending(at))
                .collect();
            if let Some(found) = open.iter().find(|q| {
                q.approval
                    .as_ref()
                    .is_some_and(|a| same_request(a, &approval))
            }) {
                return Ok(FiledApproval {
                    question: (*found).clone(),
                    existing: true,
                });
            }
            // A chat sends one report at a time: the report it asked for before is withdrawn.
            if approval.kind == ApprovalKind::ResultReturn {
                let (earlier, rest): (Vec<&Question>, Vec<&Question>) =
                    open.into_iter().partition(|q| {
                        q.approval.as_ref().is_some_and(|a| {
                            a.kind == ApprovalKind::ResultReturn && same_chat(a, &approval)
                        })
                    });
                for question in earlier {
                    let mut withdrawn = question.clone();
                    withdrawn.withdrawn_at = Some(at);
                    changes.push(message_change(
                        &project_dir,
                        &Message::Question(withdrawn),
                        false,
                    )?);
                }
                open = rest;
            }
            if open.len() >= MAX_OPEN_APPROVALS {
                return Err(CliError::OrchestratorRefused {
                    reason: "too_many_requests".into(),
                });
            }
        }
        // The board writes the question in its saved language; a stored question keeps its words.
        let lang = saved_lang(shared);
        let mut question = Question {
            id: String::new(),
            body: body_of(&approval, &title, lang),
            tasks: Vec::new(),
            choices: approval_choices(lang),
            recommended: None,
            reply: None,
            withdrawn_at: approval.refused.as_ref().map(|_| at),
            held_at: None,
            created_at: at,
            urgent: Some(urgent_reason(approval.kind, lang).to_string()),
            approval: Some(approval),
            kind: Default::default(),
            request_id: None,
        };
        if let Some(d) = question_defect(&question) {
            return Err(CliError::InvalidValue {
                field: format!("approval.{}", d.field),
                reason: d.reason,
            });
        }
        let mut project_file = reader::read_project_file(shared, project)?;
        let number = project_file.next_question_id;
        project_file.next_question_id = number
            .checked_add(1)
            .ok_or_else(|| io::write_error("project.json", "The question number overflowed."))?;
        save_project(shared, &project_dir, &project_file)?;
        question.id = format!("Q-{number}");
        changes.push(message_change(
            &project_dir,
            &Message::Question(question.clone()),
            true,
        )?);
        save_changes(&project_dir, changes)?;
        Ok(FiledApproval {
            question,
            existing: false,
        })
    }

    /// The approval requests of the project, oldest first: open, answered, and withdrawn.
    pub fn approval_requests(&self, project: &ProjectId) -> Result<Vec<Question>, CliError> {
        let shared = self.shared_dir();
        let project_dir = reader::project_dir_checked(shared, project)?;
        let index = QaIndex::load(shared, &project_dir)?;
        let mut found: Vec<Question> = index
            .questions()
            .filter(|q| q.approval.is_some())
            .cloned()
            .collect();
        found.sort_by_key(|q| record::question_number(&q.id));
        Ok(found)
    }

    /// Withdraw the open requests that waited longer than their lifetime. Returns their IDs.
    pub fn withdraw_expired_approvals(
        &self,
        project: &ProjectId,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let index = QaIndex::load(shared, &project_dir)?;
        let mut changes = Vec::new();
        let mut ids = Vec::new();
        for question in index.questions().filter(|q| q.approval_expired(at)) {
            let mut withdrawn = question.clone();
            withdrawn.withdrawn_at = Some(at);
            changes.push(message_change(
                &project_dir,
                &Message::Question(withdrawn),
                false,
            )?);
            ids.push(question.id.clone());
        }
        if !changes.is_empty() {
            save_changes(&project_dir, changes)?;
        }
        Ok(ids)
    }
}
