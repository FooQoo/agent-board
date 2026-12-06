//! Narrowing the progress table to the tasks of one version.

use std::collections::HashSet;

use super::Progress;
use crate::domain::VersionFilter;
use crate::business::store::reader::ProjectSnapshot;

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
    scope: &crate::business::store::AgentScope,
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
    scope: Option<&crate::business::store::AgentScope>,
    filter: Option<&VersionFilter>,
) {
    if let Some(scope) = scope {
        scope_reminders(table, snapshot, scope);
        scope_cards(table, snapshot, scope);
    }
    if let Some(filter) = filter {
        narrow(table, snapshot, filter);
    }
}

/// Hide everything that belongs to a card the session was not started for: a board run works on
/// its card (or, for an epic's run, the cards of its epic), so the table lists only those. A scope
/// without cards leaves the table as it is.
pub(super) fn scope_cards(
    table: &mut Progress,
    snapshot: &ProjectSnapshot,
    scope: &crate::business::store::AgentScope,
) {
    let Some(cards) = &scope.cards else { return };
    let kept: HashSet<i64> = snapshot
        .tasks
        .iter()
        .filter(|task| cards.covers(task.id, task.epic_id.as_deref()))
        .map(|task| task.id)
        .collect();
    let kept_epics: HashSet<&str> = snapshot
        .tasks
        .iter()
        .filter(|task| kept.contains(&task.id))
        .filter_map(|task| task.epic_id.as_deref())
        .chain(match cards {
            crate::business::store::RunCards::Epic(epic) => Some(epic.as_str()),
            crate::business::store::RunCards::Card(_) => None,
        })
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
    table
        .epics_to_close
        .retain(|epic| kept_epics.contains(epic.id.as_str()));
    for section in [&mut table.awaiting_answer, &mut table.done]
        .into_iter()
        .flatten()
    {
        section.retain(|task| kept.contains(&task.id));
    }
    // A request aimed at another card is not this session's; one aimed at no card stays.
    table.requests.retain(|request| {
        snapshot
            .requests
            .iter()
            .find(|r| r.id == request.id)
            .and_then(|r| r.target_task_id)
            .is_none_or(|target| kept.contains(&target))
    });
    table.answers.retain(|answer| {
        answer.tasks.is_empty() || answer.tasks.iter().any(|id| kept.contains(id))
    });
    scope_reminders_to_cards(table, &kept, &kept_epics);
}

/// Drop the reminders that name a task, an epic, or a message the narrowed table no longer has.
fn scope_reminders_to_cards(table: &mut Progress, kept: &HashSet<i64>, kept_epics: &HashSet<&str>) {
    let messages: HashSet<String> = table
        .requests
        .iter()
        .map(|r| r.id.clone())
        .chain(table.answers.iter().map(|a| a.id.clone()))
        .collect();
    table.reminders.retain(|reminder| {
        reminder.task_id.is_none_or(|id| kept.contains(&id))
            && reminder
                .epic_id
                .as_deref()
                .is_none_or(|id| kept_epics.contains(id))
            && reminder
                .message_id
                .as_ref()
                .is_none_or(|id| messages.contains(id))
    });
}
