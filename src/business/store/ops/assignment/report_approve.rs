//! A person's answer to a request of any kind: an orchestrator request opens its connection,
//! and a request to write one report to a protected card is only answered. Only the board's own
//! person-only routes call these.

use super::orchestrator_approve::{pending_request, refused, runs_board_work_of, save_answer};
use super::*;
use crate::business::decisions::record::{self, APPROVE, ApprovalKind, Message, QaIndex};

impl FileStore {
    /// Approve the request `question_id` of any kind: an orchestrator request opens its
    /// connection, and a report request is only answered, so the chat that asked can write that
    /// one report (see `FileStore::return_result`). Nothing else is granted.
    pub fn approve_request(
        &self,
        project: &ProjectId,
        question_id: &str,
        via: ApprovedVia,
        now: DateTime<Utc>,
        runs_board_work: &RunsBoardWork<'_>,
    ) -> Result<ApprovedRequest, CliError> {
        if request_kind(self.shared_dir(), project, question_id)? == ApprovalKind::Orchestrator {
            return self
                .approve_orchestrator(project, question_id, via, now, runs_board_work)
                .map(ApprovedRequest::Orchestrator);
        }
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let index = QaIndex::load(shared, &dir)?;
        let question = pending_request(&index, question_id, ApprovalKind::ResultReturn, at)?;
        let approval = question
            .approval
            .as_ref()
            .expect("a request has its approval");
        if runs_board_work_of(approval, runs_board_work)? {
            return Err(refused(record::REFUSED_BOARD_SESSION));
        }
        let task_id = approval.report.as_ref().map_or(0, |r| r.task_id);
        save_answer(shared, &dir, question, APPROVE, at, None)?;
        Ok(ApprovedRequest::Report { task_id })
    }
}

/// What approving a request granted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovedRequest {
    /// The connection of the chat that asked to be an orchestrator.
    Orchestrator(OrchestratorView),
    /// The one report the chat asked to write to this card.
    Report { task_id: i64 },
}

/// The kind of the approval request `id`. A question's kind never changes, so it is read
/// without the lock; the answer is decided again under it.
pub(super) fn request_kind(
    shared: &std::path::Path,
    project: &ProjectId,
    id: &str,
) -> Result<ApprovalKind, CliError> {
    let dir = crate::business::store::reader::project_dir_checked(shared, project)?;
    let index = QaIndex::load(shared, &dir)?;
    match index.find(id) {
        Some(Message::Question(q)) => q
            .approval
            .as_ref()
            .map(|a| a.kind)
            .ok_or_else(|| CliError::MessageNotFound { id: id.into() }),
        _ => Err(CliError::MessageNotFound { id: id.into() }),
    }
}
