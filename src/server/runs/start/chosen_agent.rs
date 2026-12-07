//! The card takes the agent a person chose for its run, so the next run, and the epic it belongs
//! to, continue with it.

use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::store::WorkId;

/// Give the card the agent `agent_id` its run `work` was registered with. It is called only once
/// the run is registered, so a start that is refused leaves the card's agent as it was; until
/// then the run keeps the chosen agent of its own. A card that cannot change its agent now (a
/// card of its epic is running) still runs with the chosen agent this once.
///
/// The worker may already have started the new run. The start lock keeps every other start out,
/// so that run is the card's only one, and it runs as the chosen agent: it does not hold the
/// change up. A running card of the same epic still does.
pub(super) fn give_card(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    agent_id: &str,
    work: WorkId,
) {
    let this_run_aside = |shared: &std::path::Path, project: &ProjectId, views: &mut [TaskView]| {
        crate::system::runs::state::overlay_tasks(shared, project, views);
        for view in views.iter_mut().filter(|view| view.id == task_id) {
            view.run_state = None;
        }
    };
    let given = files.assign_task_agent(
        project,
        task_id,
        Some(agent_id),
        &this_run_aside,
        crate::clock::now(),
    );
    // Once the card has the agent, the run follows the card's agent again.
    if given.is_ok()
        && let Err(error) = state.runtime.store.drop_kept_agent(work)
    {
        // The run still starts as the chosen agent, which the card now has as well.
        eprintln!("run start: card #{task_id} keeps its agent for the queued run: {error}");
    }
}
