//! The order of an epic's cards: its waves, with the cards no wave names after them, one each, in
//! board order. A card may run once every card of the waves before its own is done.

use std::collections::HashSet;

use crate::domain::{Column, ProjectId};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::model::{EpicView, TaskView};

/// The waves of `epic` in order; cards that no wave names follow, one each, in board order.
pub(crate) fn ordered_waves(epic: &EpicView, tasks: &[TaskView]) -> Vec<Vec<i64>> {
    let mut members: Vec<&TaskView> = tasks
        .iter()
        .filter(|task| task.epic_id.as_deref() == Some(epic.id.as_str()))
        .collect();
    members.sort_by_key(|task| (task.position, task.id));
    let mut waves = if epic.waves_error {
        Vec::new()
    } else {
        epic.waves.clone()
    };
    let named: HashSet<i64> = waves.iter().flatten().copied().collect();
    waves.extend(
        members
            .iter()
            .filter(|task| !named.contains(&task.id))
            .map(|task| vec![task.id]),
    );
    waves
}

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
    let snapshot = files.board(project)?;
    let Some(epic_id) = snapshot
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .and_then(|task| task.epic_id.as_deref())
    else {
        return Ok(None);
    };
    let Some(epic) = snapshot.epics.iter().find(|e| e.id.as_str() == epic_id) else {
        return Ok(None);
    };
    let waves = ordered_waves(epic, &snapshot.tasks);
    // A card that is not on the board any more (archived) no longer holds anything back.
    let is_done = |id: i64| {
        snapshot
            .tasks
            .iter()
            .find(|task| task.id == id)
            .is_none_or(|task| task.task_status == Column::Done)
    };
    Ok(earlier_incomplete(&waves, is_done, task_id))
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
