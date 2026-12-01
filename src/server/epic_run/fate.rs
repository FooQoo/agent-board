//! How an epic stands for what is kept for its run: its worktree, and the run's slot. The run
//! outlives every single card; it is finished only when the epic is.

use std::path::Path;

use crate::domain::{Assignee, Column, ProjectId};
use crate::file_store::layout;
use crate::file_store::reader::ProjectSnapshot;
use crate::file_store::validate::EpicId;

/// What the board says about an epic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EpicFate {
    /// Cards of the run are still to do, or it has none yet.
    Active,
    /// It has cards of the run and each of them is done or archived.
    Done,
    /// The epic does not exist any more.
    Gone,
}

/// The fate of `epic` in `view`, a read of its project. An epic missing from the read is gone
/// only when its folder is, so an epic whose file cannot be parsed is never taken for a deleted
/// one.
pub(crate) fn epic_fate(
    shared: &Path,
    project: &ProjectId,
    view: &ProjectSnapshot,
    epic: &str,
) -> EpicFate {
    if !view
        .epics
        .iter()
        .any(|candidate| candidate.id.as_str() == epic)
    {
        let Ok(id) = EpicId::normalize(epic) else {
            return EpicFate::Active;
        };
        let dir = layout::epic_dir(&layout::project_dir(shared, project), &id);
        return if dir.exists() {
            EpicFate::Active
        } else {
            EpicFate::Gone
        };
    }
    // Only the cards the run does count: a person's card, a draft, or a card still in the Backlog
    // is not the run's to finish, so it does not keep the epic's worktree for ever.
    let mut cards = view
        .tasks
        .iter()
        .filter(|task| {
            task.epic_id.as_deref() == Some(epic)
                && task.assignee == Assignee::Ai
                && task.draft.is_none()
                && task.task_status != Column::Backlog
        })
        .peekable();
    if cards.peek().is_none() {
        return EpicFate::Active;
    }
    if cards.all(|task| task.archived_at.is_some() || task.task_status == Column::Done) {
        EpicFate::Done
    } else {
        EpicFate::Active
    }
}

/// Whether the epic's run has left nothing behind in its worktree: no uncommitted change, and
/// no commit of the branch that the remote lacks while the remote has the branch. A run that
/// cannot be read counts as settled, so a missing worktree never keeps a run for ever.
pub(crate) fn run_settled(store: &crate::runtime::RuntimeStore, project: &str, key: i64) -> bool {
    use crate::runtime::worktree::Mode;
    use crate::runtime::worktree::git::Git;
    let Ok(Some(row)) = store.worktree_of(project, key) else {
        return true;
    };
    if row.mode != Mode::Worktree || !row.path.is_dir() {
        return true;
    }
    let git = Git::new(&row.path);
    if git
        .run(&["status", "--porcelain"])
        .is_ok_and(|status| !status.trim().is_empty())
    {
        return false;
    }
    let remote = format!("refs/remotes/origin/{}", row.branch);
    if git.run(&["rev-parse", "--verify", "-q", &remote]).is_err() {
        return true;
    }
    let range = format!("{remote}..HEAD");
    let ahead = git
        .run(&["rev-list", "--count", &range])
        .ok()
        .and_then(|count| count.trim().parse::<usize>().ok())
        .unwrap_or(0);
    ahead == 0
}
