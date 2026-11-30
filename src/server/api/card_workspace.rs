//! The folder a card's run works in: the card's own git worktree when its project's folder is a
//! git repository that can have one, otherwise the project's folder itself.

use std::path::{Path, PathBuf};

use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::rap::worktree::Mode;
use crate::server::AppState;

/// Gives the card its worktree (created on the first call, the same one afterwards) and binds
/// it to the project, so the hook and `rap` resolve the project from inside it. A folder that
/// cannot have a worktree is the card's workspace as it is today. Runs git, so call it from a
/// blocking thread and outside a database transaction.
pub(crate) fn card_workspace(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    title: &str,
    repo: &Path,
) -> Result<PathBuf, String> {
    let row = state
        .rap
        .worktrees
        .ensure_worktree(project.as_str(), task_id, title, repo)
        .map_err(|e| format!("The card's worktree could not be prepared: {e}"))?;
    if row.mode == Mode::Worktree {
        files
            .bind_worktree(project, &row.path)
            .map_err(|e| format!("The card's worktree could not be bound: {e}"))?;
    }
    Ok(row.path)
}
