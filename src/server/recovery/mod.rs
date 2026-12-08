//! Automatic recovery of the runs of cards that stopped.
//!
//! The run-state sweep (`run_state_sweep`) derives why each card stopped (`RunReason`). A stop
//! that a second try can undo is retried here, within bounds (see `policy`):
//!
//! - `failed`, `stalled`, `denied`, and `ended_unmet`: the same agent resumes the saved session,
//!   with a note that says why the run stopped (see `resume_note`). A stalled run is stopped
//!   first.
//! - `rate_limited` and `auth_required`: the card is handed to another live agent that has the
//!   execution role and a tool and whose provider is not at its own limit, in ID order, in the
//!   same worktree and branch and with the run logs in its first message. With no such agent a
//!   usage limit is waited out. No other stop ever changes the agent.
//!
//! Each automatic recovery is one line in the card's history and never a notification. What the
//! recovery has done is counted in `board_recovery`; the count is forgotten when the card makes
//! progress and when it is older than the recovery window. A card of an epic is left to the
//! epic's own run, except a run a person explicitly had started alone outside its planned epic's
//! run (`orchestrate run --force`), which is recovered as the run of a card outside an epic.
//!
//! Three limits keep it from running away. Only a stop that happened while this server ran, and
//! that is not older than `AGBOARD_RECOVERY_WINDOW_MINUTES` (two hours), is recovered, so an install
//! does not wake every old stop at once. `autoRecovery: false` in `agent-policy.json`, or
//! `AGBOARD_AUTO_RECOVERY=0`, turns the whole recovery off, retries and hand-overs alike. And an owner
//! gets at most eight automatic recoveries in 24 hours, whatever progress it makes.

pub(super) mod answers;
mod ask;
pub(in crate::server) use ask::is_recovery_choices;
mod epic;
mod policy;
mod stalled;
mod step;
mod target;

use std::sync::{Arc, OnceLock};

use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::domain::{ProjectId, RunReason, RunStateInfo};
use crate::server::AppState;
use crate::system::runs::RunOwner;
use step::Step;

/// When this server first looked for stops: what stopped before is left alone.
static BOOT: OnceLock<i64> = OnceLock::new();
/// A card that stopped, as the run-state sweep saw it.
#[derive(Clone)]
pub(super) struct Stopped {
    pub project: ProjectId,
    pub task: TaskView,
    pub info: RunStateInfo,
    /// What the owner has achieved: its acceptance conditions met plus its results delivered.
    pub progress: i64,
    /// Set when the run is an epic's. `task` is then the first card the epic has left to do.
    pub epic: Option<epic::EpicRun>,
}

impl Stopped {
    /// A card that stopped.
    pub(super) fn card(project: ProjectId, task: TaskView, info: RunStateInfo) -> Self {
        let progress = step::progress_of(&task);
        Stopped {
            project,
            task,
            info,
            progress,
            epic: None,
        }
    }

    /// The owner of the run, and the number its run goes by: the card's, or the epic's key.
    pub(super) fn owner(&self) -> RunOwner {
        match &self.epic {
            Some(epic) => RunOwner::Epic(epic.key),
            None => RunOwner::Card(self.task.id),
        }
    }

    /// What the log calls the owner of the run.
    pub(super) fn subject(&self) -> String {
        match &self.epic {
            Some(epic) => format!("epic {}", epic.id.as_str()),
            None => format!("card #{}", self.task.id),
        }
    }

    pub(super) fn key(&self) -> i64 {
        self.epic.as_ref().map_or(self.task.id, |epic| epic.key)
    }
}

/// Adds the epics of the project whose run stopped to what the sweep recovers.
pub(super) fn collect_epics(
    state: &AppState,
    project: &ProjectId,
    view: &crate::business::store::reader::ProjectSnapshot,
    runs: &std::collections::HashMap<crate::system::runs::state::CardKey, crate::domain::RunFacts>,
    now: i64,
    out: &mut Vec<Stopped>,
) {
    epic::collect(state, project, view, runs, now, out);
}

/// Whether a stop is one the recovery may undo.
fn reason_wanted(info: &RunStateInfo) -> bool {
    matches!(
        info.reason,
        Some(
            RunReason::Failed
                | RunReason::Stalled
                | RunReason::Denied
                | RunReason::EndedUnmet
                | RunReason::RateLimited
                | RunReason::AuthRequired
        )
    )
}

/// Whether the recovery looks at a card in this state at all.
pub(super) fn wants(
    state: &AppState,
    project: &ProjectId,
    task: &TaskView,
    info: &RunStateInfo,
) -> bool {
    if task.awaiting_answer || !reason_wanted(info) {
        return false;
    }
    let Some(epic) = task.epic_id.as_deref() else {
        return true;
    };
    // A card of an epic is left to the epic's own run, except a run a person explicitly had
    // started alone outside its planned epic's run: its recovery continues that run.
    use crate::server::runs::start::alone::{Standing, standing};
    matches!(
        standing(state, project, task.id, Some(epic)),
        Ok(Standing::Continues)
    )
}

/// Whether the question of the `raised` row is still open: asked, or held until sleep ends.
pub(super) fn question_open(files: &FileStore, project: &ProjectId, id: &str) -> bool {
    use crate::business::decisions::record::QuestionStatus;
    files
        .question(project, id)
        .is_ok_and(|q| matches!(q.status, QuestionStatus::Open | QuestionStatus::Held))
}

/// Leave a run stopped after a person chose so: it counts as stopped by a person, so nothing
/// resumes it again. A run that waits to start is ended at once (see `system::cleanup`); one
/// that has already ended, or that started meanwhile, only has the stop recorded.
fn leave_stopped(state: &AppState, work: crate::system::store::WorkId, queued: bool) {
    let runtime = &state.runtime;
    let files = FileStore::open(&state.shared);
    let ended = match queued {
        true => runtime.end_run(&files, work, crate::system::cleanup::RunEnd::Stopped),
        false => Ok(crate::system::cleanup::Ended::Starting),
    };
    // A run that has ended, or that a dispatch took meanwhile, keeps the stop all the same: its
    // end is then read as a stop and nothing resumes it.
    let result = match ended {
        Ok(crate::system::cleanup::Ended::Released) => Ok(()),
        Ok(_) => runtime
            .store
            .request_board_run_stop(work, chrono::Utc::now().timestamp()),
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        eprintln!("recovery: leaving work {} stopped failed: {error}", work.0);
    }
}

/// A person acted on the card (ran it, stopped it, answered): what the board counted against it
/// starts again, and the question it raised is forgotten unless it is still open.
pub(in crate::server) fn person_acted(state: &AppState, project: &ProjectId, task_id: i64) {
    person_acted_on(state, project, &RunOwner::Card(task_id));
}

/// [`person_acted`] for any owner: an epic's run too.
pub(in crate::server) fn person_acted_on(state: &AppState, project: &ProjectId, owner: &RunOwner) {
    let store = &state.runtime.store;
    let _ = store.clear_recovery(project.as_str(), owner);
    let files = FileStore::open(&state.shared);
    let raised = store
        .recovery_rows(project.as_str(), owner)
        .unwrap_or_default()
        .into_iter()
        .find(|row| row.kind == "raised");
    if raised.is_some_and(|row| !question_open(&files, project, &row.question_id)) {
        let _ = store.clear_raised(project.as_str(), owner);
    }
}

/// Recovers what can be recovered, once. It runs on the sweep's blocking thread.
pub(super) fn recover(state: &Arc<AppState>, stopped: &[Stopped]) {
    let now = chrono::Utc::now().timestamp();
    let boot = *BOOT.get_or_init(|| now);
    let data_dir = crate::system::mode::data_dir_of(&state.shared);
    let on = crate::system::permissions::user_policy_in(&data_dir).auto_recovery;
    if !policy::enabled(on) || stopped.is_empty() {
        return;
    }
    let _ = state
        .runtime
        .store
        .expire_recovery(now - policy::WINDOW_SECS);
    for card in stopped {
        let Some(reason) = card.info.reason else {
            continue;
        };
        let since = card.info.since.map(|at| at.timestamp());
        if !policy::fresh(reason, since, boot, now, policy::max_age()) {
            continue;
        }
        let owner = card.owner();
        let progress = card.progress;
        let mut rows = state
            .runtime
            .store
            .recovery_rows(card.project.as_str(), &owner)
            .unwrap_or_default();
        if rows
            .iter()
            .any(|row| row.kind != "cap" && row.kind != "raised" && progress > row.progress)
        {
            let _ = state
                .runtime
                .store
                .clear_recovery(card.project.as_str(), &owner);
            rows.retain(|row| row.kind == "cap" || row.kind == "raised");
        }
        let step = Step {
            state,
            card,
            reason,
            owner,
            rows: &rows,
            progress,
            now,
        };
        if step.capped() {
            continue;
        }
        match reason {
            RunReason::RateLimited | RunReason::AuthRequired => step.hand_over(),
            _ => step.retry(),
        }
    }
}
