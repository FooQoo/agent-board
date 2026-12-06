//! The `run` event of a task's Detail stream: what the card's run button needs, so the button
//! appears with the detail and reads nothing more. Each part comes from the function that answers
//! its own route, so the event and the routes cannot disagree.
//!
//! The parts are taken from the read of the project the Detail is sent from (the server's index),
//! not from the files: reading them takes the project's lock and parses every task, which kept a
//! large project's preview waiting for a second.

use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::business::store::reader::ProjectSnapshot;
use crate::business::store::validate::EpicId;
use crate::domain::{Assignee, Column};
use crate::server::AppState;
use crate::server::contracts::detail::DetailEvent;

use crate::server::api::runtime_bridge::board_run_json_in;

/// The `run` event for `task`, or `None` for a card that shows no run button (a person's card, a
/// draft, a backlog card, or a card without an agent that is not done) and when any part cannot
/// be read: the button then reads its parts itself.
pub(super) fn run_event(
    state: &AppState,
    read: &ProjectSnapshot,
    task: &TaskView,
) -> Option<DetailEvent> {
    let done = task.task_status == Column::Done;
    let runnable = matches!(task.task_status, Column::Todo | Column::Doing) || done;
    if task.assignee != Assignee::Ai || task.draft.is_some() || !runnable {
        return None;
    }
    if !done && task.agent_id.is_none() {
        return None;
    }
    let files = FileStore::open(&state.shared);
    let project = &read.project.id;
    let has_tool = match &task.agent_id {
        Some(id) => files
            .registered_agent(project, id)
            .ok()?
            .is_some_and(|agent| agent.tool.is_some()),
        None => false,
    };
    // The states the Summary shows, so the detail and the board agree.
    let board = state.run_states.board_of(&files, read);
    let run = board_run_json_in(state, &board, task.id).ok()?;
    let epic_run = match &task.epic_id {
        Some(epic) => {
            let epic = EpicId::normalize(epic).ok()?;
            let view = crate::server::epic_run::epic_run_view_in(state, &board, &epic).ok()?;
            Some(serde_json::to_value(view).ok()?)
        }
        None => None,
    };
    Some(DetailEvent::Run {
        has_tool,
        run,
        epic_run,
    })
}
