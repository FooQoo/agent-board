//! The folder a card's run works in: the card's own git worktree when its project's folder is a
//! git repository that can have one, otherwise the project's folder itself.

use std::path::{Path, PathBuf};

use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::worktree::WorktreeError;

/// Why a card has no workspace now.
#[derive(Debug)]
pub(crate) struct WorkspaceError {
    /// Whether waiting helps: the worktree limit is reached and one may be freed.
    pub waits: bool,
    pub reason: String,
}

impl From<WorkspaceError> for String {
    fn from(error: WorkspaceError) -> String {
        error.reason
    }
}

/// Gives the card its worktree (created on the first call, the same one afterwards). Its row in
/// `agboard.db` is what lets the hook and `agboard` resolve the project from inside it
/// (`system::worktree::folders`). A folder that
/// cannot have a worktree is the card's workspace as it is today. Runs git and the project's
/// setup command, so call it from a blocking thread and outside a database transaction.
pub(crate) fn card_workspace(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    title: &str,
    repo: &Path,
) -> Result<PathBuf, WorkspaceError> {
    let row = state
        .runtime
        .worktrees
        .ensure_worktree(project.as_str(), task_id, title, repo)
        .map_err(|e| WorkspaceError {
            waits: matches!(e, WorktreeError::Limit(_)),
            reason: match e {
                WorktreeError::Limit(_) | WorktreeError::Setup(_) => e.to_string(),
                other => format!("The card's worktree could not be prepared: {other}"),
            },
        })?;
    Ok(row.path)
}
