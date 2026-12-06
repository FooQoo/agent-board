//! The order of an epic's cards: its waves, with the cards no wave names after them, one each, in
//! board order. A card may run once every card of the waves before its own is done.

use crate::business::store::FileStore;
pub(crate) use crate::business::store::model::ordered_waves;
use crate::business::store::reader::ProjectSnapshot;
use crate::domain::{Column, ProjectId};
use crate::error::CliError;

/// The first card, in order, of a wave before `task`'s own that is not done; `None` when `task`
/// is in no wave, is in the first wave, or every earlier card is done.
pub(crate) fn earlier_incomplete(
    waves: &[Vec<i64>],
    is_done: impl Fn(i64) -> bool,
    task: i64,
) -> Option<i64> {
    let at = waves.iter().position(|wave| wave.contains(&task))?;
    waves[..at]
        .iter()
        .flatten()
        .copied()
        .find(|id| !is_done(*id))
}

/// The card that stops `task_id` from running yet, by the order of its epic.
pub(crate) fn order_blocker(
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
) -> Result<Option<i64>, CliError> {
    Ok(order_blocker_in(
        &crate::system::runs::state::view::board(files, project)?,
        task_id,
    ))
}

/// [`order_blocker`] in a board read already made (see [`FileStore::board`]).
pub(crate) fn order_blocker_in(snapshot: &ProjectSnapshot, task_id: i64) -> Option<i64> {
    let epic_id = snapshot
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .and_then(|task| task.epic_id.as_deref())?;
    // The cards of an open-ended epic keep no order: each runs on its own.
    if crate::domain::is_open_ended_epic(epic_id) {
        return None;
    }
    let epic = snapshot.epics.iter().find(|e| e.id.as_str() == epic_id)?;
    let waves = ordered_waves(epic, &snapshot.tasks);
    // A card that is not on the board any more (archived) no longer holds anything back.
    let is_done = |id: i64| {
        snapshot
            .tasks
            .iter()
            .find(|task| task.id == id)
            .is_none_or(|task| task.task_status == Column::Done)
    };
    earlier_incomplete(&waves, is_done, task_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_waits_for_every_card_of_the_waves_before_its_own() {
        let waves = vec![vec![1, 2], vec![3], vec![4]];
        let done = |ids: &'static [i64]| move |id: i64| ids.contains(&id);
        assert_eq!(earlier_incomplete(&waves, done(&[]), 1), None);
        assert_eq!(earlier_incomplete(&waves, done(&[]), 2), None);
        assert_eq!(earlier_incomplete(&waves, done(&[1]), 3), Some(2));
        assert_eq!(earlier_incomplete(&waves, done(&[1, 2]), 3), None);
        assert_eq!(earlier_incomplete(&waves, done(&[1, 2]), 4), Some(3));
        assert_eq!(earlier_incomplete(&waves, done(&[1, 2, 3]), 4), None);
        assert_eq!(earlier_incomplete(&waves, done(&[]), 9), None);
    }
}
