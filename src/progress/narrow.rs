//! Narrowing the progress table to the tasks of one version.

use std::collections::HashSet;

use super::Progress;
use crate::domain::VersionFilter;
use crate::file_store::reader::ProjectSnapshot;

/// Hide the tasks that `filter` does not keep from every task list of the table.
pub(super) fn narrow(table: &mut Progress, snapshot: &ProjectSnapshot, filter: &VersionFilter) {
    let kept: HashSet<i64> = snapshot
        .tasks
        .iter()
        .filter(|task| filter.keeps(task.planned_version.as_deref()))
        .map(|task| task.id)
        .collect();
    for epic in &mut table.epics {
        epic.tasks.retain(|task| kept.contains(&task.id));
    }
    table.epics.retain(|epic| !epic.tasks.is_empty());
    table.unassigned.retain(|task| kept.contains(&task.id));
    table.next_tasks.retain(|task| kept.contains(&task.id));
    table
        .final_result_missing
        .retain(|task| kept.contains(&task.id));
    for section in [&mut table.awaiting_answer, &mut table.done]
        .into_iter()
        .flatten()
    {
        section.retain(|task| kept.contains(&task.id));
    }
}

/// Keep the periodic progress nudge (`stale-running`) only for tasks that belong to the session's
/// agent now: a former assignee is never asked to write into, or pause, a task it no longer holds.
pub(super) fn scope_reminders(
    table: &mut Progress,
    snapshot: &ProjectSnapshot,
    scope: &crate::file_store::AgentScope,
) {
    table.reminders.retain(|reminder| {
        reminder.rule != "stale-running"
            || reminder.task_id.is_some_and(|id| {
                snapshot
                    .tasks
                    .iter()
                    .find(|task| task.id == id)
                    .is_some_and(|task| scope.owns(task.agent_id.as_deref()))
            })
    });
}

/// Apply the session scope to the reminders, then the version filter to the task lists.
pub(super) fn apply(
    table: &mut Progress,
    snapshot: &ProjectSnapshot,
    scope: Option<&crate::file_store::AgentScope>,
    filter: Option<&VersionFilter>,
) {
    if let Some(scope) = scope {
        scope_reminders(table, snapshot, scope);
    }
    if let Some(filter) = filter {
        narrow(table, snapshot, filter);
    }
}
