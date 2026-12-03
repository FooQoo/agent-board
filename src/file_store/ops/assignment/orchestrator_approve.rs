//! A person's answer to an orchestrator request, and the end of orchestrator connections. Only
//! the board's own person-only routes call these; no chat or agent has a path to them.

use super::orchestrator::push_orchestrator_locked;
use super::*;
use crate::file_store::qa::{
    self, APPROVE, AnswerVia, DENY, Message, MessageState, QaIndex, Question, Reply,
};
use crate::file_store::transaction::save_batch_locked;
use crate::file_store::validate;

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
fn runs_board_work(shared: &std::path::Path, approval: &qa::Approval) -> Result<bool, CliError> {
    let database = data_dir(shared).join(crate::brand::DB_FILE);
    if !database.is_file() {
        return Ok(false);
    }
    let mut processes: Vec<(u32, String)> =
        vec![(approval.process_pid, approval.process_fingerprint.clone())];
    for entry in &approval.chain {
        if let Some(pid) = entry.split_once(':').and_then(|(p, _)| p.parse().ok()) {
            processes.push((pid, entry.clone()));
        }
    }
    crate::runtime::RuntimeStore::open(&database)
        .and_then(|store| store.runs_any_work_of(&processes))
        .map_err(|error| CliError::DatabaseError {
            reason: error.to_string(),
        })
}

fn refused(reason: &str) -> CliError {
    CliError::OrchestratorRefused {
        reason: reason.into(),
    }
}

/// The approval request `id`, still waiting for a person, or why it cannot be answered.
fn pending_request<'a>(
    index: &'a QaIndex,
    id: &str,
    now: DateTime<Utc>,
) -> Result<&'a Question, CliError> {
    let question = match index.find(id) {
        Some(Message::Question(q)) if q.approval.is_some() => q,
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
                Err(refused(qa::REFUSED_BOARD_SESSION))
            } else if question.approval_expired(now) {
                Err(refused("expired"))
            } else {
                Ok(question)
            }
        }
    }
}

/// The question as a person's choice closes it. The reply is the person's, so no chat can write it.
fn answered(
    question: &Question,
    choice: &str,
    text: Option<String>,
    at: DateTime<Utc>,
) -> Question {
    let mut next = question.clone();
    next.reply = Some(Reply {
        choice: Some(choice.into()),
        text,
        images: Vec::new(),
        via: AnswerVia::Ui,
        at,
        accepted_at: Some(at),
    });
    next
}

fn save_answer(
    project_dir: &std::path::Path,
    question: &Question,
    choice: &str,
    text: Option<String>,
    at: DateTime<Utc>,
) -> Result<(), CliError> {
    let change = super::super::qa::message_change(
        project_dir,
        &Message::Question(answered(question, choice, text, at)),
        false,
    )?;
    save_batch_locked(project_dir, vec![change])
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
    ) -> Result<OrchestratorView, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let index = QaIndex::load(shared, &dir)?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let question = match pending_request(&index, question_id, at) {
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
        if runs_board_work(shared, approval)? {
            return Err(refused(qa::REFUSED_BOARD_SESSION));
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
        save(shared, &connections_path(&dir), &connections)?;
        save_answer(&dir, question, APPROVE, None, at)?;
        Ok(OrchestratorView::from(&record))
    }

    /// Deny the request `question_id`: the question is answered and no connection is made. With
    /// a `note` the answer is the choice `other` and its note, which denies all the same.
    pub fn deny_orchestrator(
        &self,
        project: &ProjectId,
        question_id: &str,
        note: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<(), CliError> {
        let text = match note {
            Some(note) => Some(validate::normalize_answer_text(note)?.ok_or_else(|| {
                CliError::InvalidValue {
                    field: "text".into(),
                    reason: "The choice other needs a note that says the answer.".into(),
                }
            })?),
            None => None,
        };
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let index = QaIndex::load(shared, &dir)?;
        let question = pending_request(&index, question_id, at)?;
        let choice = if text.is_some() {
            validate::OTHER
        } else {
            DENY
        };
        save_answer(&dir, question, choice, text, at)
    }
}
