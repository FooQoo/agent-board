//! A person's answer to an orchestrator request, and the end of orchestrator connections. Only
//! the board's own person-only routes call these; no chat or agent has a path to them.

use super::orchestrator::push_orchestrator_locked;
use super::*;
use crate::business::decisions::record::{
    self, APPROVE, AnswerVia, ApprovalKind, DENY, Message, MessageState, QaIndex, Question, Reply,
};
use crate::business::store::ops::save::save_changes;

/// An orchestrator connection with no activity for this long is ended.
pub const ORCHESTRATOR_IDLE_HOURS: i64 = 12;

/// Where the person approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovedVia {
    Phone,
    Local,
}

impl ApprovedVia {
    pub fn as_str(self) -> &'static str {
        match self {
            ApprovedVia::Phone => "phone",
            ApprovedVia::Local => "local",
        }
    }
}

/// An active orchestrator connection as the person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestratorView {
    pub id: String,
    pub tool: String,
    pub working_folder: String,
    pub session_label: String,
    pub approved_via: Option<String>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub approved_at: Option<DateTime<Utc>>,
    #[serde(with = "crate::clock::serde_utc")]
    pub last_activity_at: DateTime<Utc>,
}

impl From<&ConnectionRecord> for OrchestratorView {
    fn from(record: &ConnectionRecord) -> Self {
        Self {
            id: record.id.clone(),
            tool: record.tool.clone(),
            working_folder: record.working_folder.clone().unwrap_or_default(),
            session_label: record.session_label.clone(),
            approved_via: record.approved_via.clone(),
            approved_at: record.approved_at,
            last_activity_at: record.last_activity_at,
        }
    }
}

pub(super) fn is_orchestrator(record: &ConnectionRecord) -> bool {
    record.role == ConnectionRole::Orchestrator && is_active(record)
}

/// The data area, which holds `agboard.db` and the secret files: the parent of the shared folder.
pub(super) fn data_dir(shared: &std::path::Path) -> std::path::PathBuf {
    shared
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf()
}

/// Whether the chat, or one of the processes between it and the system, is the process of work
/// the board has not released: a session the board started never becomes an orchestrator.
/// `runs_board_work` answers it for the processes of the chain.
fn runs_board_work_of(
    approval: &record::Approval,
    runs_board_work: &RunsBoardWork<'_>,
) -> Result<bool, CliError> {
    let mut processes: Vec<(u32, String)> =
        vec![(approval.process_pid, approval.process_fingerprint.clone())];
    for entry in &approval.chain {
        if let Some(pid) = entry.split_once(':').and_then(|(p, _)| p.parse().ok()) {
            processes.push((pid, entry.clone()));
        }
    }
    runs_board_work(&processes)
}

/// Whether one of the processes (a process id and its fingerprint) runs work the board has not
/// released. The caller reads it from the board's run records.
pub type RunsBoardWork<'a> = dyn Fn(&[(u32, String)]) -> Result<bool, CliError> + 'a;

fn refused(reason: &str) -> CliError {
    CliError::OrchestratorRefused {
        reason: reason.into(),
    }
}

/// The approval request `id` of `kind`, still waiting for a person, or why it cannot be
/// answered.
fn pending_request<'a>(
    index: &'a QaIndex,
    id: &str,
    kind: ApprovalKind,
    now: DateTime<Utc>,
) -> Result<&'a Question, CliError> {
    let question = match index.find(id) {
        Some(Message::Question(q)) if q.approval.as_ref().is_some_and(|a| a.kind == kind) => q,
        _ => return Err(CliError::MessageNotFound { id: id.into() }),
    };
    match question.state() {
        MessageState::Withdrawn => Err(CliError::QuestionWithdrawn {
            ids: vec![id.into()],
        }),
        MessageState::Closed => Err(CliError::QuestionAnswered {
            ids: vec![id.into()],
        }),
        MessageState::Held => Err(CliError::MessageNotFound { id: id.into() }),
        MessageState::Open => {
            let approval = question.approval.as_ref().expect("checked above");
            if approval.refused.is_some() {
                Err(refused(record::REFUSED_BOARD_SESSION))
            } else if question.approval_expired(now) {
                Err(refused("expired"))
            } else {
                Ok(question)
            }
        }
    }
}

/// The question as a person's choice closes it. The reply is the person's, so no chat can write it.
fn answered(question: &Question, choice: &str, at: DateTime<Utc>) -> Question {
    let mut next = question.clone();
    next.reply = Some(Reply {
        choice: Some(choice.into()),
        text: None,
        images: Vec::new(),
        via: AnswerVia::Ui,
        at,
        accepted_at: Some(at),
    });
    next
}

/// Save the person's answer, with `connections` when the answer opens a connection: one batch,
/// so a failure never leaves a connection open for a request that is still waiting, nor a
/// request approved without its connection. Either way the approval can simply be tried again.
fn save_answer(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    question: &Question,
    choice: &str,
    at: DateTime<Utc>,
    connections: Option<&ConnectionsFile>,
) -> Result<(), CliError> {
    let mut changes = vec![crate::business::decisions::message_change(
        project_dir,
        &Message::Question(answered(question, choice, at)),
        false,
    )?];
    if let Some(connections) = connections {
        changes.push(connections_change(shared, project_dir, connections)?);
    }
    save_changes(project_dir, changes)
}

impl FileStore {
    /// Approve the request `question_id`: re-check it under the project lock, open the
    /// connection from the digest the request holds, and answer the question as a person.
    /// Approving again returns the connection that is still active.
    pub fn approve_orchestrator(
        &self,
        project: &ProjectId,
        question_id: &str,
        via: ApprovedVia,
        now: DateTime<Utc>,
        runs_board_work: &RunsBoardWork<'_>,
    ) -> Result<OrchestratorView, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let index = QaIndex::load(shared, &dir)?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let question = match pending_request(&index, question_id, ApprovalKind::Orchestrator, at) {
            Err(CliError::QuestionAnswered { ids }) => {
                // A repeat finds the connection the first approval opened.
                let digest = index
                    .question(question_id)
                    .filter(|q| q.reply.as_ref().and_then(|r| r.choice.as_deref()) == Some(APPROVE))
                    .and_then(|q| q.approval.as_ref())
                    .map(|a| a.secret_digest.clone());
                return connections
                    .connections
                    .iter()
                    .find(|c| is_orchestrator(c) && Some(&c.secret_digest) == digest.as_ref())
                    .map(OrchestratorView::from)
                    .ok_or(CliError::QuestionAnswered { ids });
            }
            other => other?,
        };
        let approval = question
            .approval
            .as_ref()
            .expect("a request has its approval");
        if runs_board_work_of(approval, runs_board_work)? {
            return Err(refused(record::REFUSED_BOARD_SESSION));
        }
        let new = NewOrchestrator {
            tool: &approval.tool,
            session_label: &approval.session_label,
            session_key: &approval.session_key,
            working_folder: &approval.working_folder,
            process_pid: approval.process_pid,
            process_fingerprint: &approval.process_fingerprint,
        };
        // One session, one record: the same process and tool, whatever key it carries.
        let record = push_orchestrator_locked(
            &mut connections,
            &new,
            approval.secret_digest.clone(),
            Some(via.as_str()),
            at,
            &|c| {
                c.process_pid == Some(approval.process_pid)
                    && c.process_fingerprint.as_deref()
                        == Some(approval.process_fingerprint.as_str())
                    && c.tool == approval.tool
            },
        )?;
        save_answer(shared, &dir, question, APPROVE, at, Some(&connections))?;
        Ok(OrchestratorView::from(&record))
    }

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
        let approval = question.approval.as_ref().expect("a request has its approval");
        if runs_board_work_of(approval, runs_board_work)? {
            return Err(refused(record::REFUSED_BOARD_SESSION));
        }
        let task_id = approval.report.as_ref().map_or(0, |r| r.task_id);
        save_answer(shared, &dir, question, APPROVE, at, None)?;
        Ok(ApprovedRequest::Report { task_id })
    }

    /// Deny the request `question_id`, of any kind: the question is answered and nothing is
    /// granted.
    pub fn deny_orchestrator(
        &self,
        project: &ProjectId,
        question_id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), CliError> {
        let kind = request_kind(self.shared_dir(), project, question_id)?;
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let index = QaIndex::load(shared, &dir)?;
        let question = pending_request(&index, question_id, kind, at)?;
        save_answer(shared, &dir, question, DENY, at, None)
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
fn request_kind(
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
