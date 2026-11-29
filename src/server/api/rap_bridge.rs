use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use super::parse_task_id;
use super::rap::{now_secs, rap_error};
use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::rap::scheduler::Provider;
use crate::rap::{NewWork, WorkId, WorkKind};
use crate::server::AppState;
use crate::server::response::agpj_error_response;
use crate::server::sessions::Tool;
use crate::server::store::{parse_project_id, with_files};

/// Maps an agent's tool name to the RAP provider that runs it; `None` for no tool or an
/// unknown one.
pub(super) fn provider_for_tool(tool: Option<&str>) -> Option<Provider> {
    match Tool::parse(tool?) {
        Tool::ClaudeCode => Some(Provider::ClaudeCode),
        Tool::Codex => Some(Provider::Codex),
        Tool::Unknown => None,
    }
}

/// The provider of the tool set on the agent a task is assigned to.
pub(super) fn task_provider(
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
) -> Result<Option<Provider>, crate::error::AgpjError> {
    let tool = files.task_agent_tool(project, task_id)?;
    Ok(provider_for_tool(tool.as_deref()))
}

/// Bridges an existing board task into `rap.db`, authorizes direct execution, and
/// queues it for immediate single-item dispatch.
pub(super) async fn run_board_task(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, raw_id)): AxumPath<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return agpj_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let shared = state.shared.clone();
    let pid_for_read = project_id.clone();
    let task = match with_files(&state, move |store| store.task(&pid_for_read, task_id)).await {
        Ok(task) => task,
        Err(error) => return agpj_error_response(&error),
    };
    let (_, workspace) = match resolve_project(&FileStore::open(&shared), &project_id) {
        Ok(pair) => pair,
        Err(error) => return agpj_error_response(&error),
    };
    let pid_for_tool = project_id.clone();
    let provider = match with_files(&state, move |store| {
        task_provider(&store, &pid_for_tool, task_id)
    })
    .await
    {
        Ok(Some(provider)) => provider,
        Ok(None) => {
            return (
                    StatusCode::CONFLICT,
                    Json(serde_json::json!({
                        "error": "This task has no agent with a tool set; choose a tool for its agent in settings."
                    })),
                )
                    .into_response();
        }
        Err(error) => return agpj_error_response(&error),
    };
    // The check and the enqueue hold one lock, so two requests for the same task cannot both
    // pass the check before either has queued its work.
    let _guard = RUN_NOW_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(reason) = duplicate_run_blocker(&state, &project_id, task_id) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": reason })),
        )
            .into_response();
    }
    if let Some(reason) = stopped_run_blocker(&state, &project_id, task_id) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": reason })),
        )
            .into_response();
    }
    if let Some(reason) = manual_run_blocker(&state, &workspace, provider, now_secs()) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": reason })),
        )
            .into_response();
    }
    match enqueue_board_task(
        &state,
        &project_id,
        &workspace,
        &task.title,
        &task.description,
        task.position,
        provider,
        task_id,
    ) {
        Ok(work_id) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "workId": work_id.0, "queued": true })),
        )
            .into_response(),
        Err(error) => rap_error(error),
    }
}

/// Serializes the duplicate check and the enqueue of "Run now" requests.
pub(super) static RUN_NOW_LOCK: Mutex<()> = Mutex::new(());

/// Why a run cannot start because work for the same task is already queued or running.
pub(super) fn duplicate_run_blocker(
    state: &AppState,
    project_id: &ProjectId,
    task_id: i64,
) -> Option<String> {
    match state
        .rap
        .store
        .board_run_state(project_id.as_str(), task_id)
    {
        Ok(run) if run.state == "queued" => Some("This task is already queued to run.".to_owned()),
        Ok(run) if run.state == "running" => Some("This task is already running.".to_owned()),
        Ok(_) => None,
        Err(error) => Some(error.to_string()),
    }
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

/// The state of the latest run started from the board for a task: `none`, `queued`,
/// `running`, or `ended` with its exit code and any permission denials.
pub(super) async fn board_task_run_state(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, raw_id)): AxumPath<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return agpj_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    match state
        .rap
        .store
        .board_run_state(project_id.as_str(), task_id)
    {
        Ok(run) => Json(run).into_response(),
        Err(error) => rap_error(error),
    }
}

pub(super) fn manual_run_blocker(
    state: &AppState,
    workspace: &Path,
    provider: Provider,
    now: i64,
) -> Option<String> {
    let in_flight = state.rap.scheduler.in_flight().ok()?;
    let settings = state.rap.scheduler.settings().ok()?;
    if in_flight.len() >= settings.max_sessions.get() as usize {
        return Some("Another RAP session is already running.".to_owned());
    }
    let canonical = std::fs::canonicalize(workspace).ok()?;
    if in_flight.iter().any(|f| f.claim.workspace == canonical) {
        return Some("This workspace is already in use by another RAP work item.".to_owned());
    }
    // A paused or retry-waiting attempt holds no session slot but keeps its workspace
    // reservation, and the scheduler silently skips every other work item on that workspace.
    let reserved_by: Option<i64> = state
        .rap
        .store
        .read(|conn| {
            use rusqlite::OptionalExtension;
            Ok(conn
                .query_row(
                    "SELECT work_id FROM scheduler_workspaces WHERE path = ?1",
                    [canonical.to_string_lossy().as_ref()],
                    |row| row.get(0),
                )
                .optional()?)
        })
        .ok()
        .flatten();
    if let Some(work_id) = reserved_by {
        return Some(format!(
            "This workspace is reserved by paused RAP work item {work_id}; finish or cancel it first."
        ));
    }
    let provider_str = match provider {
        Provider::Codex => "codex",
        Provider::ClaudeCode => "claude_code",
    };
    let retry_at: Option<i64> = state
        .rap
        .store
        .read(|conn| {
            use rusqlite::OptionalExtension;
            Ok(conn
                .query_row(
                    "SELECT retry_at FROM scheduler_provider_wait WHERE provider = ?1",
                    [provider_str],
                    |row| row.get(0),
                )
                .optional()?)
        })
        .ok()
        .flatten();
    if let Some(until) = retry_at.filter(|until| *until > now) {
        return Some(format!(
            "Provider {provider_str} is rate-limited until unix {until}."
        ));
    }
    None
}

/// Registers a board task in `rap.db` as an authorized direct-execution work item and queues
/// it for a manual run.
#[allow(clippy::too_many_arguments)]
pub(super) fn enqueue_board_task(
    state: &AppState,
    project_id: &ProjectId,
    workspace: &Path,
    title: &str,
    description: &str,
    rank: i64,
    provider: Provider,
    task_id: i64,
) -> Result<WorkId, crate::rap::RapError> {
    let item = state.rap.store.create_work(NewWork {
        project_id: project_id.as_str(),
        workspace,
        kind: WorkKind::Task,
        parent_epic_id: None,
        title,
        rank,
    })?;
    state
        .rap
        .scheduler
        .configure_work(item.id, provider, false)?;
    let files = FileStore::open(&state.shared);
    let pending = super::notes::pending_notes(&files, project_id, task_id);
    let project_name = resolve_project(&files, project_id)
        .map(|(name, _)| name)
        .unwrap_or_else(|_| project_id.to_string());
    let texts: Vec<String> = pending.iter().map(|n| n.body.clone()).collect();
    let brief = super::run_brief::run_brief(task_id, title, description, &texts, &project_name);
    state
        .rap
        .store
        .authorize_direct_execution(item.id, brief.as_bytes(), "human", now_secs())?;
    state
        .rap
        .store
        .link_board_run(item.id, project_id.as_str(), task_id)?;
    // The notes travel inside the first instruction, so each is delivered the "brief" way.
    super::notes::mark_delivered(&files, project_id, &pending);
    state.rap.enqueue_manual_run(item.id);
    state
        .rap
        .notify("direct_authorized", Some(item.id), Some(item.version));
    Ok(item.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_name_maps_to_its_provider() {
        assert_eq!(
            provider_for_tool(Some("claude-code")),
            Some(Provider::ClaudeCode)
        );
        assert_eq!(provider_for_tool(Some("codex")), Some(Provider::Codex));
        assert_eq!(provider_for_tool(Some("other")), None);
        assert_eq!(provider_for_tool(None), None);
    }
}
