//! How an epic stands for what is kept for its run: its worktree, and the run's slot. The run
//! outlives every single card; it is finished only when the epic is.

use std::path::Path;

use crate::domain::{Column, ProjectId};
use crate::file_store::layout;
use crate::file_store::reader::ProjectSnapshot;
use crate::file_store::validate::EpicId;

/// What the board says about an epic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EpicFate {
    /// Cards of the epic are still to do, or it has none yet.
    Active,
    /// It has cards and each of them is done or archived.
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
    let mut cards = view
        .tasks
        .iter()
        .filter(|task| task.epic_id.as_deref() == Some(epic))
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
