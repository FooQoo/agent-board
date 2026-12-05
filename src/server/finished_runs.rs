//! Ending the runs of cards that are done, archived, or deleted.
//!
//! The run-state sweep calls `release_finished_runs` every round. Each work item still open for
//! such a card, or for an epic that is done or gone, is ended through `RuntimeHost::end_run`
//! (see `runtime::run_end`): a live process is stopped first, and what the run holds is given
//! back once the worker has seen it leave. What was done goes to the server's log, so a stale
//! row that appears again can be seen.

use std::time::Duration;

use super::AppState;
use crate::file_store::FileStore;
use crate::runtime::run_end::{Ended, RunEnd, card_fate, run_finished};
use crate::runtime::worktree::CardFate;

/// How long the sweep waits for the worker to see a stopped process leave.
const CONFIRM_WAIT: Duration = Duration::from_secs(10);

/// End the runs of finished cards and tidy the rows nothing needs. Returns whether anything
/// was released.
pub(super) fn release_finished_runs(state: &AppState) -> bool {
    let runtime = &state.runtime;
    let open = match runtime.scheduler.open_card_works() {
        Ok(open) => open,
        Err(error) => {
            eprintln!("run states: listing the work of cards failed: {error}");
            return false;
        }
    };
    let files = FileStore::open(&state.shared);
    let mut released = false;
    for work in open {
        let fate = card_fate(&files, &runtime.store, &work.project_id, work.task_id);
        if !run_finished(&runtime.store, &work.project_id, work.task_id, fate) {
            continue;
        }
        let end = if fate == CardFate::Gone {
            RunEnd::Deleted
        } else {
            RunEnd::Finished
        };
        let what = format!(
            "work {} of card #{} of project {}",
            work.work_id.0, work.task_id, work.project_id
        );
        match runtime.end_run_and_wait(&files, work.work_id, end, None::<fn()>, CONFIRM_WAIT) {
            Ok(Ended::Released) => {
                released = true;
                eprintln!("run states: finished {what}, whose card is done, archived, or deleted");
            }
            // Looked at again in the next round.
            Ok(Ended::Starting) => {}
            Ok(Ended::Stopping) => {
                eprintln!(
                    "run states: the end of the stopped process of {what} is not confirmed yet"
                );
            }
            Ok(Ended::Alive) => eprintln!("run states: the process of {what} did not stop"),
            Err(error) => eprintln!("run states: finishing {what} failed: {error}"),
        }
    }
    match runtime.scheduler.tidy_stale_rows() {
        Ok(0) => {}
        Ok(count) => {
            released = true;
            eprintln!("run states: tidied {count} stale scheduler row(s)");
        }
        Err(error) => eprintln!("run states: tidying the scheduler failed: {error}"),
    }
    if released {
        // The slot is free: let the worker start the card that waits for it.
        runtime.wake_worker();
    }
    released
}
