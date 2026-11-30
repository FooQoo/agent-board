//! Starting a run from a board card: the one path behind "Run now" and the epic series.

use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::rap::{RapError, SessionPhase, WorkId};
use crate::server::AppState;

use super::card_workspace::card_workspace;
use super::rap::now_secs;
use super::rap_bridge::{
    RUN_NOW_LOCK, RunBlock, duplicate_run_blocker, enqueue_board_task, run_blocker, task_provider,
};

/// Why a card's run was not started.
#[derive(Debug)]
pub(crate) enum StartError {
    Cli(CliError),
    Rap(RapError),
    /// The card cannot run now. `kind` tells whether waiting helps.
    Refused {
        kind: Refusal,
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The card has no agent, or its agent has no tool.
    NoTool,
    /// A run of the card, a session slot, or the workspace is taken; it can start later.
    Busy,
    /// A person stopped the card's run; a note resumes it.
    Stopped,
    /// The card's workspace (its git worktree) could not be prepared.
    Workspace,
}

fn refused(kind: Refusal, reason: impl Into<String>) -> StartError {
    StartError::Refused {
        kind,
        reason: reason.into(),
    }
}

/// Bridge a board card into `rap.db`, authorize its direct execution, and queue it. The checks
/// and the enqueue hold one lock, so two starts of the same card cannot both pass.
pub(crate) fn start_board_run(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
) -> Result<WorkId, StartError> {
    start_card_run(state, project, task_id, false)
}

/// [`start_board_run`], or with `queue_when_busy` a run that waits for a free slot or
/// workspace instead of being refused: it is accepted and shows as queued, and the scheduler
/// sweep starts it when the running session ends. Any other reason still refuses the run.
pub(crate) fn start_card_run(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    queue_when_busy: bool,
) -> Result<WorkId, StartError> {
    let files = FileStore::open(&state.shared);
    let task = files.task(project, task_id).map_err(StartError::Cli)?;
    let (_, repo) = resolve_project(&files, project).map_err(StartError::Cli)?;
    let provider = task_provider(&files, project, task_id)
        .map_err(StartError::Cli)?
        .ok_or_else(|| {
            refused(
                Refusal::NoTool,
                "This task has no agent with a tool set; choose a tool for its agent in settings.",
            )
        })?;
    // A card that is running or stopped is refused before it gets a worktree. The checks run
    // again under the lock below.
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(refused(Refusal::Busy, reason));
    }
    if let Some(reason) = stopped_run_blocker(state, project, task_id) {
        return Err(refused(Refusal::Stopped, reason));
    }
    // Git runs here, outside the lock: another start must not wait behind a fetch.
    let workspace =
        card_workspace(state, &files, project, task_id, &task.title, &repo).map_err(|e| {
            // At the worktree limit the card waits, as it does for a session slot.
            let kind = if e.waits {
                Refusal::Busy
            } else {
                Refusal::Workspace
            };
            refused(kind, e.reason)
        })?;
    let _guard = RUN_NOW_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(refused(Refusal::Busy, reason));
    }
    if let Some(reason) = stopped_run_blocker(state, project, task_id) {
        return Err(refused(Refusal::Stopped, reason));
    }
    match run_blocker(
        state,
        &workspace,
        provider,
        SessionPhase::Execution,
        now_secs(),
    ) {
        Some(RunBlock::Busy(_)) if queue_when_busy => {}
        Some(block) => return Err(refused(Refusal::Busy, block.into_reason())),
        None => {}
    }
    enqueue_board_task(
        state,
        project,
        &workspace,
        &task.title,
        &task.description,
        task.position,
        provider,
        task_id,
    )
    .map_err(StartError::Rap)
}

/// Why "Run now" does not start a second run: a person stopped the card's run and its session
/// is saved, so the run continues from where it stopped when a note arrives.
fn stopped_run_blocker(state: &AppState, project_id: &ProjectId, task_id: i64) -> Option<String> {
    let store = &state.rap.store;
    let stopped = store
        .board_run_state(project_id.as_str(), task_id)
        .is_ok_and(|run| run.state == "ended" && run.stopped);
    let saved = store
        .board_saved_session(project_id.as_str(), task_id)
        .is_ok_and(|saved| saved.is_some());
    (stopped && saved).then(|| {
        "This task was stopped; send it a note to continue from where it stopped.".to_owned()
    })
}
