//! Delivering the notes of a card that is not running by resuming its saved session: a new
//! run of the same card starts from the provider's session id, and its first message is the
//! pending notes. The run follows the rules of "Run now": it is refused while another run of
//! the card is queued or running, while the workspace is in use, and when the assignee has no
//! tool.

use crate::domain::{Assignee, ProjectId, RunState};
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::file_store::qa::{DeliveryWay, RequestView};
use crate::rap::scheduler::Provider;
use crate::rap::{NewWork, SavedSession, WorkId, WorkKind};
use crate::server::AppState;

use super::brief::pending_notes;
use crate::server::api::card_workspace::card_workspace;
use crate::server::api::rap::now_secs;
use crate::server::api::rap_bridge::{
    RUN_NOW_LOCK, duplicate_run_blocker, manual_run_blocker, task_provider,
};

fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Codex => "codex",
        Provider::ClaudeCode => "claude_code",
    }
}

/// What delivering by resume needs, found before the note is stored.
pub(super) struct ResumePlan {
    saved: SavedSession,
    provider: Provider,
}

/// Whether a note for the card is delivered by resuming its saved session, and if so whether
/// that can happen now. `Ok(None)` means another way delivers it: the card is running (a live
/// session or the hook), is a person's card, or has no saved session (the first instruction
/// or the hook). `Err(reason)` means the session would be resumed but cannot be, and says why.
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
    let Some(saved) = saved else {
        return Ok(None);
    };
    let provider = match task_provider(files, project, task_id).map_err(|e| e.to_string())? {
        Some(provider) => provider,
        None => {
            return Err(
                "This task has no agent with a tool set; choose a tool for its agent in settings."
                    .to_owned(),
            );
        }
    };
    if provider_name(provider) != saved.provider {
        return Err(format!(
            "The saved session belongs to {}, but the agent of this task now uses {}.",
            saved.provider,
            provider_name(provider)
        ));
    }
    let (_, repo) = resolve_project(files, project).map_err(|e| e.to_string())?;
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(reason);
    }
    // The saved session continues in the card's own worktree, the one it started in.
    let workspace = card_workspace(state, files, project, task_id, &task.title, &repo)?;
    if let Some(reason) = manual_run_blocker(state, &workspace, provider, now_secs()) {
        return Err(reason);
    }
    Ok(Some(ResumePlan { saved, provider }))
}

/// Resume the saved session with every pending note of the card, and record them delivered.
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
    let notes: Vec<RequestView> = pending_notes(files, project, task_id);
    if notes.is_empty() {
        return Err("The notes were delivered already.".to_owned());
    }
    let (_, repo) = resolve_project(files, project).map_err(|e| e.to_string())?;
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(reason);
    }
    let task = files.task(project, task_id).map_err(|e| e.to_string())?;
    let workspace = card_workspace(state, files, project, task_id, &task.title, &repo)?;
    if let Some(reason) = manual_run_blocker(state, &workspace, plan.provider, now_secs()) {
        return Err(reason);
    }
    let texts: Vec<String> = notes.iter().map(|n| n.body.clone()).collect();
    let brief = crate::server::api::run_brief::resume_brief(task_id, &texts);
    let work = start(
        state,
        project,
        &workspace,
        &task.title,
        task.position,
        &plan,
        task_id,
        &brief,
    )
    .map_err(|e| e.to_string())?;
    for note in &notes {
        let _ =
            files.mark_note_delivered(project, &note.id, DeliveryWay::Resume, crate::clock::now());
    }
    Ok(work)
}

#[allow(clippy::too_many_arguments)]
fn start(
    state: &AppState,
    project: &ProjectId,
    workspace: &std::path::Path,
    title: &str,
    rank: i64,
    plan: &ResumePlan,
    task_id: i64,
    brief: &str,
) -> Result<WorkId, crate::rap::RapError> {
    let item = state.rap.store.create_work(NewWork {
        project_id: project.as_str(),
        workspace,
        kind: WorkKind::Task,
        parent_epic_id: None,
        title,
        rank,
    })?;
    state
        .rap
        .scheduler
        .configure_work(item.id, plan.provider, false)?;
    let contract = state.rap.store.authorize_direct_execution(
        item.id,
        brief.as_bytes(),
        "human",
        now_secs(),
    )?;
    state.rap.store.seed_resume_session(
        item.id,
        contract.id,
        &plan.saved.provider,
        &plan.saved.native_id,
    )?;
    state
        .rap
        .store
        .link_board_run(item.id, project.as_str(), task_id)?;
    state.rap.enqueue_manual_run(item.id);
    state
        .rap
        .notify("direct_authorized", Some(item.id), Some(item.version));
    Ok(item.id)
}
