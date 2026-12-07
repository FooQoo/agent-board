//! What a change of a card's agent does to the card's run from the board.
//!
//! The card file is the one place that names the card's agent; a run of the card that has not
//! started reads it when it starts. A run that only waits to start was queued with the earlier
//! agent's tool and first message, so it is given up before the agent changes, and queued again
//! afterwards for the card's agent then: the scheduler never sees the new agent with the earlier
//! tool. A run in progress belongs to the earlier agent's process, so it is stopped and the card
//! waits, as a card an agent runs by itself does when its agent changes.
//!
//! A change of one card of an epic changes every open AI card of the epic, so each of those cards
//! is handled the same way.

use std::collections::HashMap;
use std::sync::Arc;

use axum::http::HeaderMap;

use crate::business::store::FileStore;
use crate::domain::{Assignee, Column, ProjectId};
use crate::server::AppState;
use crate::server::runs::start::options::waiting_work;
use crate::server::runs::start::{Order, StartOptions, start_card_run_with};
use crate::system::cleanup::{Ended, RunEnd};
use crate::system::{runs::RunOwner, store::WorkId};

/// The cards a change of `task_id`'s agent may change, with the agent each runs as now: the card
/// itself and, for a card of an epic, the epic's other open AI cards.
fn cards_and_agents(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
) -> HashMap<i64, Option<String>> {
    let files = FileStore::open(&state.shared);
    let Ok(board) = files.board(project) else {
        return HashMap::new();
    };
    let epic = board
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .and_then(|task| task.epic_id.clone());
    board
        .tasks
        .iter()
        .filter(|task| {
            task.id == task_id
                || (epic.is_some()
                    && task.epic_id == epic
                    && task.assignee == Assignee::Ai
                    && task.archived_at.is_none()
                    && task.task_status != Column::Done)
        })
        .map(|task| (task.id, task.agent_id.clone()))
        .collect()
}

/// What a change of agent holds while it is made: the agent of each card it may change, and the
/// cards whose waiting run it gave up.
pub(super) struct Held {
    before: HashMap<i64, Option<String>>,
    released: Vec<i64>,
}

/// Before the agent of `task_id` changes: give up the run that waits to start of each card the
/// change may reach, so none of them starts in the meantime.
pub(super) fn hold_waiting_runs(state: &AppState, project: &ProjectId, task_id: i64) -> Held {
    let before = cards_and_agents(state, project, task_id);
    let mut released = Vec::new();
    let files = FileStore::open(&state.shared);
    for id in before.keys() {
        if let Some(work) = waiting_work(state, project, *id)
            && matches!(
                state
                    .runtime
                    .end_run(&files, WorkId(work), RunEnd::Replaced),
                Ok(Ended::Released)
            )
        {
            released.push(*id);
        }
    }
    Held { before, released }
}

/// After the change (made or refused): queue the runs given up again, each for its card's agent
/// now, and stop a run in progress of a card whose agent changed when it runs as another agent.
pub(super) async fn follow_agent_change(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    project: &ProjectId,
    task_id: i64,
    held: Held,
) {
    if !held.released.is_empty() {
        let state = state.clone();
        let project = project.clone();
        let released = held.released.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let options = StartOptions {
                queue_when_busy: true,
                // Each run was already let through when it was queued.
                order: Order::Ignore,
                ..StartOptions::DEFAULT
            };
            for id in released {
                let _ = start_card_run_with(&state, &project, id, &options);
            }
            state.runtime.wake_worker();
        })
        .await;
    }
    let after = cards_and_agents(state, project, task_id);
    for (id, agent) in after {
        let Some(agent) = agent else { continue };
        if held.before.get(&id).cloned().flatten().as_deref() == Some(agent.as_str()) {
            continue;
        }
        let running = state
            .runtime
            .store
            .board_run_state(project.as_str(), id)
            .is_ok_and(|run| run.state == "running");
        let running_as = state
            .runtime
            .store
            .latest_run_agent_of(project.as_str(), &RunOwner::Card(id))
            .ok()
            .flatten();
        if running && running_as.is_some_and(|running| running != agent) {
            super::run_stop::stop_card_run_or_note(state, headers, project, id).await;
        }
    }
}
