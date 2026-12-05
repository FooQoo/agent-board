//! Whether the owner of a run is finished: the one judgment of done, archived, and deleted that
//! the run-state sweep, the worktree sweep, and the scheduler's count of free slots share.
//!
//! A card is read from its file. A card or a project that cannot be read is never taken for a
//! deleted one: it is deleted only when its folder is gone, so a file that is being written, or
//! that fails to parse, keeps its run and its worktree. The run of an epic (a negative key)
//! follows the epic: it outlives every single card, and is finished only when the epic is.

use std::path::Path;

use crate::domain::{Assignee, Column, ProjectId};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::layout;
use crate::file_store::model::TaskView;
use crate::file_store::reader::ProjectSnapshot;
use crate::file_store::validate::EpicId;
use crate::runtime::worktree::CardFate;
use crate::runtime::{RuntimeStore, is_run_key};

/// What the board says about the owner of a run: a card, or the epic whose run goes by the
/// negative key `task`.
pub fn card_fate(files: &FileStore, store: &RuntimeStore, project: &str, task: i64) -> CardFate {
    let Ok(id) = project.parse::<ProjectId>() else {
        return CardFate::Active;
    };
    if is_run_key(task) {
        return match store.epic_of_run_key(project, task) {
            Ok(Some(epic)) => match crate::runtime::run_state::view::board(files, &id) {
                Ok(view) => epic_fate(files.shared_dir(), &id, &view, &epic),
                Err(_) => CardFate::Active,
            },
            // A released key (see `release_epic_run`) belongs to a deleted epic.
            Ok(None) => CardFate::Gone,
            Err(_) => CardFate::Active,
        };
    }
    let read = crate::runtime::run_state::view::task(files, &id, task);
    fate_of_read(files.shared_dir(), &id, task, &read)
}

/// The fate of card `task` from a read of it the caller has already made.
pub fn fate_of_read(
    shared: &Path,
    project: &ProjectId,
    task: i64,
    read: &Result<TaskView, CliError>,
) -> CardFate {
    match read {
        Ok(card) if card.archived_at.is_some() => CardFate::Archived,
        Ok(card) if card.task_status == Column::Done => CardFate::Done,
        Ok(_) => CardFate::Active,
        Err(CliError::TaskNotFound { .. } | CliError::ProjectNotFound { .. })
            if !layout::task_dir(&layout::project_dir(shared, project), task).exists() =>
        {
            CardFate::Gone
        }
        Err(_) => CardFate::Active,
    }
}

/// Whether the run of a card or an epic in `fate` is to end. The run of an epic that is done
/// ends only once its worktree holds nothing the agent has still to commit or push.
pub fn run_finished(store: &RuntimeStore, project: &str, task: i64, fate: CardFate) -> bool {
    match fate {
        CardFate::Active => false,
        CardFate::Done if is_run_key(task) => run_settled(store, project, task),
        CardFate::Done | CardFate::Archived | CardFate::Gone => true,
    }
}

/// The fate of `epic` in `view`, a read of its project. An epic missing from the read is gone
/// only when its folder is, so an epic whose file cannot be parsed is never taken for a deleted
/// one. It is done when it has cards of the run and each of them is done or archived; with no
/// such card yet it is active.
fn epic_fate(shared: &Path, project: &ProjectId, view: &ProjectSnapshot, epic: &str) -> CardFate {
    if !view
        .epics
        .iter()
        .any(|candidate| candidate.id.as_str() == epic)
    {
        let Ok(id) = EpicId::normalize(epic) else {
            return CardFate::Active;
        };
        let dir = layout::epic_dir(&layout::project_dir(shared, project), &id);
        return if dir.exists() {
            CardFate::Active
        } else {
            CardFate::Gone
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
        return CardFate::Active;
    }
    if cards.all(|task| task.archived_at.is_some() || task.task_status == Column::Done) {
        CardFate::Done
    } else {
        CardFate::Active
    }
}

/// Whether the epic's run has left nothing behind in its worktree: no uncommitted change, and
/// no commit of the branch that the remote lacks while the remote has the branch. A run that
/// cannot be read counts as settled, so a missing worktree never keeps a run for ever.
fn run_settled(store: &RuntimeStore, project: &str, key: i64) -> bool {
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
