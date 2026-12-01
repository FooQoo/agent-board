//! Freeing the session slot and the workspace of a run whose card is done, archived, or deleted.
//!
//! The run-state sweep calls `release_finished_runs` every round. A work item that still holds
//! a slot, a reservation, or a worktree for such a card is finished: a live process is stopped
//! first (only when its recorded process id and fingerprint still match), and the scheduler is
//! woken so a queued card can take the slot. What was done goes to the server's log, so a stale
//! row that appears again can be seen.

use super::AppState;
use crate::domain::{Column, ProjectId};
use crate::file_store::index::ProjectIndex;
use crate::file_store::layout;
use crate::runtime::scheduler::process::{STOP_GRACE, is_alive_as};
use crate::runtime::scheduler::{OpenCardWork, stop_run};

/// Whether the card of a run is finished: done, archived, or deleted. A card that cannot be
/// found in a project that was read is deleted only when its folder is gone, so a card whose
/// file cannot be parsed is never taken for a deleted one. A project that was not read counts
/// as not finished. The run of an epic goes by a key, not a card: it is finished when the epic
/// is done or gone, whatever happens to a single card.
fn card_finished(state: &AppState, index: &ProjectIndex, project: &str, task: i64) -> bool {
    let shared = &state.shared;
    let Ok(id) = project.parse::<ProjectId>() else {
        return false;
    };
    let Some(view) = index.entry(&id).and_then(|entry| entry.last_good()) else {
        return false;
    };
    if crate::runtime::is_run_key(task) {
        return match state.runtime.store.epic_of_run_key(project, task) {
            // The session is stopped only once the epic is done and its worktree holds nothing
            // the agent has still to commit or push.
            Ok(Some(epic)) => match super::epic_run::epic_fate(shared, &id, view, &epic) {
                super::epic_run::EpicFate::Active => false,
                super::epic_run::EpicFate::Gone => true,
                super::epic_run::EpicFate::Done => {
                    super::epic_run::run_settled(&state.runtime.store, project, task)
                }
            },
            // A released key (see `release_epic_run`) belongs to a deleted epic.
            Ok(None) => true,
            Err(_) => false,
        };
    }
    match view.tasks.iter().find(|card| card.id == task) {
        Some(card) => card.archived_at.is_some() || card.task_status == Column::Done,
        None => !layout::task_dir(&layout::project_dir(shared, &id), task).exists(),
    }
}

/// Finish the work of finished cards and tidy the rows nothing needs. Returns whether anything
/// was released.
pub(super) fn release_finished_runs(state: &AppState) -> bool {
    let scheduler = &state.runtime.scheduler;
    let open = match scheduler.open_card_works() {
        Ok(open) => open,
        Err(error) => {
            eprintln!("run states: listing the work of cards failed: {error}");
            return false;
        }
    };
    let finished: Vec<OpenCardWork> = {
        let index = state.index.read().unwrap_or_else(|e| e.into_inner());
        open.into_iter()
            .filter(|work| card_finished(state, &index, &work.project_id, work.task_id))
            .collect()
    };
    let now = chrono::Utc::now().timestamp();
    let mut released = false;
    for work in finished {
        if let Some((pid, print)) = &work.process
            && is_alive_as(*pid, print)
        {
            // The run is final: a stop recorded first keeps it from being retried or resumed.
            let _ = state
                .runtime
                .store
                .request_board_run_stop(work.work_id, now);
            if !stop_run(&state.runtime.live, work.work_id.0, *pid, print, STOP_GRACE) {
                eprintln!(
                    "run states: the process of work {} for card #{} of project {} did not stop",
                    work.work_id.0, work.task_id, work.project_id
                );
                continue;
            }
        }
        match scheduler.finish_card_work(work.work_id, now) {
            Ok(()) => {
                released = true;
                eprintln!(
                    "run states: finished work {} of card #{} of project {}, whose card is done, archived, or deleted",
                    work.work_id.0, work.task_id, work.project_id
                );
            }
            Err(error) => eprintln!(
                "run states: finishing work {} failed: {error}",
                work.work_id.0
            ),
        }
    }
    match scheduler.tidy_stale_rows() {
        Ok(0) => {}
        Ok(count) => {
            released = true;
            eprintln!("run states: tidied {count} stale scheduler row(s)");
        }
        Err(error) => eprintln!("run states: tidying the scheduler failed: {error}"),
    }
    if released {
        // The slot is free: let the worker start the card that waits for it.
        state.runtime.notify("run_released", None, None);
    }
    released
}
