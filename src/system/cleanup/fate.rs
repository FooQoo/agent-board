//! Whether the owner of a run is finished: the one judgment of done, archived, and deleted that
//! the run-state sweep, the worktree sweep, and the scheduler's count of free slots share.
//!
//! A card is read from its file. A card or a project that cannot be read is never taken for a
//! deleted one: it is deleted only when its folder is gone, so a file that is being written, or
//! that fails to parse, keeps its run and its worktree. The run of an epic (a negative key)
//! follows the epic: it outlives every single card, and is finished only when the epic is.

use std::path::Path;

use super::RunEnd;
use crate::business::store::FileStore;
use crate::business::store::layout;
use crate::business::store::model::TaskView;
use crate::business::store::reader::ProjectSnapshot;
use crate::business::store::validate::EpicId;
use crate::domain::{Assignee, Column, ProjectId};
use crate::error::CliError;
use crate::system::worktree::CardFate;
use crate::system::{runs::is_run_key, store::RuntimeStore};

/// What the board says about the owner of a run: a card, or the epic whose run goes by the
/// negative key `task`.
pub fn card_fate(files: &FileStore, store: &RuntimeStore, project: &str, task: i64) -> CardFate {
    owner_fate(files, store, project, task).0
}

/// How the run of a card or an epic is to end now, from what the board says about its owner:
/// `None` while it goes on. A card that is done or archived, and an epic whose cards of the run
/// are all done or archived, or that has none left, end it as finished; a deleted one as
/// deleted. The run of an epic that is done ends only once its worktree holds nothing the agent
/// has still to commit or push (see [`run_settled`]). An epic left with no card of the run ends
/// it at once: no card is left to save that work, and the worktree sweep keeps a worktree that
/// holds unsaved work.
pub fn run_end_of(
    files: &FileStore,
    store: &RuntimeStore,
    project: &str,
    task: i64,
) -> Option<RunEnd> {
    match owner_fate(files, store, project, task) {
        (CardFate::Active, _) => None,
        (CardFate::Gone, _) => Some(RunEnd::Deleted),
        (CardFate::Done, Settle::Wait) if !run_settled(store, project, task) => None,
        (CardFate::Done | CardFate::Archived, _) => Some(RunEnd::Finished),
    }
}

/// Whether the end of a run that is done waits for its worktree to settle.
#[derive(Clone, Copy)]
enum Settle {
    Wait,
    No,
}

fn owner_fate(
    files: &FileStore,
    store: &RuntimeStore,
    project: &str,
    task: i64,
) -> (CardFate, Settle) {
    let Ok(id) = project.parse::<ProjectId>() else {
        return (CardFate::Active, Settle::No);
    };
    if is_run_key(task) {
        return match store.epic_of_run_key(project, task) {
            Ok(Some(epic)) => match crate::system::runs::state::view::board(files, &id) {
                Ok(view) => epic_fate(files.shared_dir(), &id, &view, &epic),
                Err(_) => (CardFate::Active, Settle::No),
            },
            // A released key (see `release_epic_run`) belongs to a deleted epic.
            Ok(None) => (CardFate::Gone, Settle::No),
            Err(_) => (CardFate::Active, Settle::No),
        };
    }
    let read = crate::system::runs::state::view::task(files, &id, task);
    (
        fate_of_read(files.shared_dir(), &id, task, &read),
        Settle::No,
    )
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

/// The fate of `epic` in `view`, a read of its project. An epic missing from the read is gone
/// only when its folder is, so an epic whose file cannot be parsed is never taken for a deleted
/// one. It is done when each of its cards of the run is done or archived, and the end of its
/// run then waits for the worktree to settle. With no card of the run left (each one moved back
/// to the Backlog, made a draft, given to a person, moved to another epic, or deleted) it is
/// done too, and its run ends at once: only an epic that ran has a key, so its run had cards.
fn epic_fate(
    shared: &Path,
    project: &ProjectId,
    view: &ProjectSnapshot,
    epic: &str,
) -> (CardFate, Settle) {
    if !view
        .epics
        .iter()
        .any(|candidate| candidate.id.as_str() == epic)
    {
        let Ok(id) = EpicId::normalize(epic) else {
            return (CardFate::Active, Settle::No);
        };
        let dir = layout::epic_dir(&layout::project_dir(shared, project), &id);
        return if dir.exists() {
            (CardFate::Active, Settle::No)
        } else {
            (CardFate::Gone, Settle::No)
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
        return (CardFate::Done, Settle::No);
    }
    if cards.all(|task| task.archived_at.is_some() || task.task_status == Column::Done) {
        (CardFate::Done, Settle::Wait)
    } else {
        (CardFate::Active, Settle::No)
    }
}

/// Whether the epic's run has left nothing behind in its worktree: no uncommitted change, and
/// no commit of the branch that the remote lacks while the remote has the branch. A run that
/// cannot be read counts as settled, so a missing worktree never keeps a run for ever.
fn run_settled(store: &RuntimeStore, project: &str, key: i64) -> bool {
    use crate::system::worktree::Mode;
    use crate::system::worktree::git::Git;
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
