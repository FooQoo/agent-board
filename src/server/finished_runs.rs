//! Ending the runs of cards that are done, archived, or deleted.
//!
//! The run-state sweep calls `release_finished_runs` every round. Each work item still open for
//! such a card, or for an epic that is done or gone, is ended through `RuntimeHost::end_run`
//! (see `system::cleanup`): a live process is stopped first, and what the run holds is given
//! back once the worker has seen it leave. What was done goes to the server's log, so a stale
//! row that appears again can be seen.

use std::time::Duration;

use super::AppState;
use crate::business::store::FileStore;
use crate::system::cleanup::{Ended, card_fate, run_end_of};
use crate::system::worktree::CardFate;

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
        let Some(end) = run_end_of(&files, &runtime.store, &work.project_id, work.task_id) else {
            continue;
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
    released |= release_epic_records(state, &files);
    purge_deleted_owners(state);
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

/// Let go of the record of each epic's run (`epic_runs`) that has ended for good: at once for
/// an epic that was deleted, from the screen or from the command line, and for an epic that is
/// done (or has no card of the run left) once nothing goes by its key any more, its worktree
/// included. Until then the run's log and state stay visible, and a run started again reuses
/// the key. A record that goes leaves the rest of the run's rows as its history (see
/// `docs/dev/reference/files.md`). Returns whether a record went.
fn release_epic_records(state: &AppState, files: &FileStore) -> bool {
    let store = &state.runtime.store;
    let rows = match store.all_epic_runs() {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("run states: listing the runs of epics failed: {error}");
            return false;
        }
    };
    let mut released = false;
    for (project, row) in rows {
        let over = match card_fate(files, store, &project, row.run_key) {
            CardFate::Gone => true,
            CardFate::Done | CardFate::Archived => {
                matches!(store.run_key_in_use(&project, row.run_key), Ok(false))
            }
            CardFate::Active => false,
        };
        if !over {
            continue;
        }
        match store.release_epic_run(&project, &row.epic_id) {
            Ok(()) => {
                released = true;
                eprintln!(
                    "run states: let go of the run of epic {} of project {project}",
                    row.epic_id
                );
            }
            Err(error) => eprintln!(
                "run states: letting go of the run of epic {} failed: {error}",
                row.epic_id
            ),
        }
    }
    released
}

/// Forget the rows of the runs of each deleted card, and of each epic run whose record was let
/// go of, once nothing goes by its number any more (see `system::cleanup::purge`). A card is
/// deleted when its folder is gone, the rule of `card_fate`, so a card that cannot be read for a
/// moment keeps its rows. The rows of a card that is done or archived stay as its history.
fn purge_deleted_owners(state: &AppState) {
    let store = &state.runtime.store;
    let owners = match store.owners_with_rows() {
        Ok(owners) => owners,
        Err(error) => {
            eprintln!("run states: listing the owners of runs failed: {error}");
            return;
        }
    };
    for owner in owners {
        let (project, task) = (owner.project_id.as_str(), owner.task_id);
        let Ok(id) = project.parse::<crate::domain::ProjectId>() else {
            continue;
        };
        let deleted = if crate::system::runs::is_run_key(task) {
            matches!(store.epic_of_run_key(project, task), Ok(None))
        } else {
            // Only a card missing from a project that is there: a shared area that cannot be
            // read for a moment (an unmounted drive) must not look like every card deleted.
            let dir = crate::business::store::layout::project_dir(&state.shared, &id);
            dir.is_dir() && !crate::business::store::layout::task_dir(&dir, task).exists()
        };
        if !deleted {
            continue;
        }
        match store.purge_owner_rows(project, task) {
            Ok(true) => eprintln!(
                "run states: forgot the runs of {} of project {project}, which was deleted",
                if task < 0 {
                    "an epic".to_owned()
                } else {
                    format!("card #{task}")
                }
            ),
            Ok(false) => {}
            Err(error) => {
                eprintln!(
                    "run states: forgetting the runs of {task} of project {project} failed: {error}"
                )
            }
        }
    }
}
