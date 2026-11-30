//! Delivering the notes of a card that is not running by starting its next run at once. The
//! run picks its session by the same rule as "Run now" (see `card_session`): it resumes the
//! saved session, or starts a new one with the reason in the card's history. It is refused
//! while another run of the card is queued or running, while the workspace is in use, and
//! when the assignee has no tool.

use crate::domain::{Assignee, ProjectId, RunState};
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::rap::WorkId;
use crate::rap::scheduler::Provider;
use crate::server::AppState;

use super::brief::pending_notes;
use crate::server::api::card_session::{CardRun, choose_session, enqueue_card_run};
use crate::server::api::card_workspace::card_workspace;
use crate::server::api::rap::now_secs;
use crate::server::api::rap_bridge::{
    RUN_NOW_LOCK, duplicate_run_blocker, manual_run_blocker, task_provider,
};

/// What delivering by a new run needs, found before the note is stored.
pub(super) struct ResumePlan {
    provider: Provider,
}

/// Whether a note for the card is delivered by starting its next run, and if so whether that
/// can happen now. `Ok(None)` means another way delivers it: the card is running (a live
/// session or the hook), is a person's card, or has no saved session (the first instruction
/// or the hook). `Err(reason)` means a run would start but cannot, and says why.
pub(super) fn plan(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
) -> Result<Option<ResumePlan>, String> {
    let task = files.task(project, task_id).map_err(|e| e.to_string())?;
    if task.agent_status == RunState::Running || task.assignee != Assignee::Ai {
        return Ok(None);
    }
    let saved = state
        .rap
        .store
        .board_saved_session(project.as_str(), task_id)
        .map_err(|e| e.to_string())?;
    if saved.is_none() {
        return Ok(None);
    }
    let provider = match task_provider(files, project, task_id).map_err(|e| e.to_string())? {
        Some(provider) => provider,
        None => {
            return Err(
                "This task has no agent with a tool set; choose a tool for its agent in settings."
                    .to_owned(),
            );
        }
    };
    let (_, repo) = resolve_project(files, project).map_err(|e| e.to_string())?;
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(reason);
    }
    // The saved session continues in the card's own worktree, the one it started in.
    let workspace = card_workspace(state, files, project, task_id, &task.title, &repo)?;
    if let Some(reason) = manual_run_blocker(state, &workspace, provider, now_secs()) {
        return Err(reason);
    }
    Ok(Some(ResumePlan { provider }))
}

/// Start the card's next run with every pending note of the card, and record them delivered.
/// The checks of [`plan`] are repeated under the lock that serializes runs, so two notes
/// sent together start one run. Returns the new work item, or why nothing started.
pub(super) fn deliver(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    plan: ResumePlan,
) -> Result<WorkId, String> {
    let _guard = RUN_NOW_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if pending_notes(files, project, task_id).is_empty() {
        return Err("The notes were delivered already.".to_owned());
    }
    let (project_name, repo) = resolve_project(files, project).map_err(|e| e.to_string())?;
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(reason);
    }
    let task = files.task(project, task_id).map_err(|e| e.to_string())?;
    let workspace = card_workspace(state, files, project, task_id, &task.title, &repo)?;
    if let Some(reason) = manual_run_blocker(state, &workspace, plan.provider, now_secs()) {
        return Err(reason);
    }
    let choice =
        choose_session(state, project, task_id, plan.provider).map_err(|e| e.to_string())?;
    enqueue_card_run(
        state,
        &CardRun {
            project,
            project_name: &project_name,
            workspace: &workspace,
            task_id,
            title: &task.title,
            description: &task.description,
            rank: task.position,
            provider: plan.provider,
            epic_id: task.epic_id.as_deref(),
            brief: None,
        },
        &choice,
    )
    .map_err(|e| e.to_string())
}
