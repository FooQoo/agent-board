//! Wait for the next eligible AI task using the shared event-driven engine.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use crate::agent::session_identity::SessionIdentity;
use crate::agent::wait_engine::{Evaluation, WaitReader, WaitResult, wait_until};
use crate::domain::{Assignee, Column, ProjectId, validate_project_name};
use crate::error::AgpjError;
use crate::file_store::AgentScope;
use crate::file_store::FileStore;
use crate::file_store::layout;
use crate::file_store::model::TaskView;
use crate::file_store::reader::ProjectSnapshot;
use crate::progress::{ProgressAnswer, ProgressRequest, open_requests, scoped_answers};

struct Reader<'a> {
    shared: &'a Path,
    project_name: &'a str,
    project_id: ProjectId,
}

impl WaitReader for Reader<'_> {
    type Snapshot = ProjectSnapshot;

    fn read(&self) -> Result<Self::Snapshot, AgpjError> {
        let snapshot = FileStore::open(self.shared)
            .board(&self.project_id)
            .map_err(|error| match error {
                AgpjError::ProjectNotFound { .. } => AgpjError::ProjectNotFound {
                    project: self.project_name.to_string(),
                },
                other => AgpjError::BoardUnavailable {
                    reason: format!("{} {}", other.message(), other.reason()),
                },
            })?;
        if let Some(problem) = snapshot.problems.first() {
            return Err(AgpjError::BoardUnavailable {
                reason: format!("{} ({}): {}", problem.file, problem.field, problem.reason),
            });
        }
        Ok(snapshot)
    }

    fn project(&self) -> &ProjectId {
        &self.project_id
    }

    /// A task wait keeps an agent session on the board, so it tells the server which one.
    fn session(&self) -> Option<SessionIdentity> {
        Some(SessionIdentity::from_env())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TaskOutput {
    kind: &'static str,
    project_id: ProjectId,
    cursor: crate::domain::ChangeCursor,
    task: TaskView,
    task_path: std::path::PathBuf,
    document_path: Option<std::path::PathBuf>,
}

/// Answers a person gave that no agent accepted. The agent acts on them and records the receipt
/// with `message accept`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnswersOutput {
    kind: &'static str,
    project_id: ProjectId,
    cursor: crate::domain::ChangeCursor,
    answers: Vec<ProgressAnswer>,
}

/// Open requests from a person. The agent reads one with `message show` and takes it with
/// `message accept`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RequestsOutput {
    kind: &'static str,
    project_id: ProjectId,
    cursor: crate::domain::ChangeCursor,
    requests: Vec<ProgressRequest>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct IdleTimeoutOutput {
    kind: &'static str,
    project_id: ProjectId,
    idle_timeout_seconds: u64,
}

/// Resolve the project name once, then track its immutable identity through
/// renames. The absolute monotonic deadline is created once and shared by all
/// notifications and the final snapshot check.
pub async fn wait_for_task(
    shared: &Path,
    project_name: &str,
    idle_timeout_seconds: u64,
) -> Result<String, AgpjError> {
    let project_name = validate_project_name(project_name)?;
    let project_id = FileStore::open(shared)
        .project_by_name(&project_name)
        .map_err(|error| match error {
            AgpjError::ProjectNotFound { .. } => AgpjError::ProjectNotFound {
                project: project_name.clone(),
            },
            other => AgpjError::BoardUnavailable {
                reason: format!("{} {}", other.message(), other.reason()),
            },
        })?
        .id;
    let reader = Reader {
        shared,
        project_name: &project_name,
        project_id: project_id.clone(),
    };

    // Work already on the board when listening starts is returned immediately.
    let initial = reader.read()?;
    if let Some(output) = ready(shared, &initial, &project_id)? {
        // No stream opens here to name the session, so the read itself is the access.
        super::session_touch::touch_from_env(&data_dir_of(shared), &project_id);
        return Ok(output);
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(idle_timeout_seconds);
    match wait_until(shared, &reader, Some(deadline), |snapshot| {
        Ok(match ready(shared, snapshot, &project_id)? {
            Some(output) => Evaluation::Ready(output),
            None => Evaluation::Continue,
        })
    })
    .await?
    {
        WaitResult::Satisfied(output) => Ok(output),
        WaitResult::DeadlineReached(_) => serde_json::to_string(&IdleTimeoutOutput {
            kind: "idle_timeout",
            project_id,
            idle_timeout_seconds,
        })
        .map_err(|error| AgpjError::BoardUnavailable {
            reason: error.to_string(),
        }),
    }
}

/// What ends the wait: an answer no agent accepted first (work waits on it), then an open
/// request (a person asked for it), else the next task.
fn ready(
    shared: &Path,
    snapshot: &ProjectSnapshot,
    project_id: &ProjectId,
) -> Result<Option<String>, AgpjError> {
    // A connected session is handed only what belongs to its agent.
    let scope = session_scope(shared, project_id);
    let answers = scoped_answers(snapshot, shared, scope.as_ref());
    if !answers.is_empty() {
        return serde_json::to_string(&AnswersOutput {
            kind: "answers",
            project_id: project_id.clone(),
            cursor: snapshot.cursor.clone(),
            answers,
        })
        .map(Some)
        .map_err(|error| AgpjError::BoardUnavailable {
            reason: error.to_string(),
        });
    }
    let requests = open_requests(snapshot);
    if !requests.is_empty() {
        return serde_json::to_string(&RequestsOutput {
            kind: "requests",
            project_id: project_id.clone(),
            cursor: snapshot.cursor.clone(),
            requests,
        })
        .map(Some)
        .map_err(|error| AgpjError::BoardUnavailable {
            reason: error.to_string(),
        });
    }
    select(snapshot, scope.as_ref())
        .map(|task| render_task(shared, snapshot, project_id, task))
        .transpose()
}

fn select<'a>(snapshot: &'a ProjectSnapshot, scope: Option<&AgentScope>) -> Option<&'a TaskView> {
    ready_tasks(snapshot)
        .into_iter()
        .find(|task| scope.is_none_or(|scope| scope.owns(task.agent_id.as_deref())))
}

/// The agent the calling session is connected as. `None` when this process holds no active
/// connection: it is then shown the whole board, and the write guard still decides what it may
/// change.
pub(crate) fn session_scope(shared: &Path, project: &ProjectId) -> Option<AgentScope> {
    let data_dir = data_dir_of(shared);
    let secret = super::connection_store::load_secret(&data_dir, project)?;
    FileStore::open(shared)
        .agent_scope(project, &secret, chrono::Utc::now())
        .ok()
}

/// The tasks an agent may pick up, in table order: AI tasks in Todo or Doing that are Idle,
/// not drafts, not archived. A Todo task is held back while an earlier wave of its epic is
/// not Done, as in the progress table's next tasks; Doing work is always resumable.
pub(crate) fn ready_tasks(snapshot: &ProjectSnapshot) -> Vec<&TaskView> {
    crate::progress::ordered_tasks(snapshot)
        .into_iter()
        .filter(|task| {
            task.assignee == Assignee::Ai
                && matches!(task.task_status, Column::Todo | Column::Doing)
                && task.agent_status.can_start()
                && task.draft.is_none()
                && task.archived_at.is_none()
                && (task.task_status != Column::Todo
                    || !crate::progress::gated_by_waves(task, snapshot))
        })
        .collect()
}

pub(crate) fn render_task(
    shared: &Path,
    snapshot: &ProjectSnapshot,
    project_id: &ProjectId,
    task: &TaskView,
) -> Result<String, AgpjError> {
    let project_dir = layout::project_dir(shared, project_id);
    let document_path = task.epic_id.as_deref().and_then(|epic_id| {
        snapshot
            .epics
            .iter()
            .find(|epic| epic.id.as_str() == epic_id)
            .map(|epic| layout::epic_document(&layout::epic_dir(&project_dir, &epic.id)))
    });
    let output = TaskOutput {
        kind: "task",
        project_id: project_id.clone(),
        cursor: snapshot.cursor.clone(),
        task: task.clone(),
        task_path: layout::task_md(&layout::task_dir(&project_dir, task.id)),
        document_path,
    };
    serde_json::to_string(&output).map_err(|error| AgpjError::BoardUnavailable {
        reason: error.to_string(),
    })
}

/// The data directory: the parent of the shared folder.
fn data_dir_of(shared: &Path) -> std::path::PathBuf {
    shared
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}
