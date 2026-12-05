//! What a change of a card's agent does to the card's run from the board.
//!
//! The card file is the one place that names the card's agent; a run of the card that has not
//! started reads it when it starts. A run that only waits to start was queued with the earlier
//! agent's tool and first message, so it is queued again for the new agent, which then starts it.
//! A run in progress belongs to the earlier agent's process, so it is stopped and the card waits,
//! as a card an agent runs by itself does when its agent changes.

use std::sync::Arc;

use axum::http::HeaderMap;

use super::board_run_start::options::release_waiting_run;
use super::board_run_start::{Order, StartOptions, start_card_run_with};
use crate::domain::ProjectId;
use crate::runtime::RunOwner;
use crate::server::AppState;

/// Hand the card's run to `agent`, the card's agent now: a run that waits to start is queued
/// again for it, and a run of another agent that is in progress is stopped. A run that cannot be
/// queued again is given up, so it never starts as the earlier agent.
pub(super) async fn follow_agent_change(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    project: &ProjectId,
    task_id: i64,
    agent: &str,
) {
    let Ok(run) = state
        .runtime
        .store
        .board_run_state(project.as_str(), task_id)
    else {
        return;
    };
    match run.state {
        "queued" => {
            let state = state.clone();
            let project = project.clone();
            let agent = agent.to_owned();
            let _ = tokio::task::spawn_blocking(move || {
                let options = StartOptions {
                    queue_when_busy: true,
                    // The run was already let through when it was queued.
                    order: Order::Ignore,
                    agent: Some(&agent),
                    recovery: None,
                };
                if start_card_run_with(&state, &project, task_id, &options).is_err() {
                    release_waiting_run(&state, &project, task_id);
                }
                state.runtime.wake_worker();
            })
            .await;
        }
        "running" => {
            let running_as = state
                .runtime
                .store
                .latest_run_agent_of(project.as_str(), &RunOwner::Card(task_id))
                .ok()
                .flatten();
            if running_as
                .as_deref()
                .is_some_and(|running| running != agent)
            {
                let _ = super::run_stop::stop_card_run(state, headers, project, task_id).await;
            }
        }
        _ => {}
    }
}
