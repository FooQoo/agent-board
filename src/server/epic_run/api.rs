//! `GET` and `POST /api/projects/{project}/epics/{epic}/run`, `POST …/run/stop`, `GET …/run/log`,
//! and `GET …/run/summary`. Pressing "Run epic" is the consent: nothing asks again. Only the board
//! page may call the writes (the write guard refuses a call without the page's token). The epic
//! has no agent of its own: the run takes the one its cards share, or the one a person chooses
//! when the run continues. The run belongs to the epic, so all of these go by the epic.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use serde_json::json;

use super::facts::{Facts, Run, View, gather, gather_from, judge};
use super::start::{Ask, EpicAgent, StartFail, Started, epic_agent, start};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::reader::ProjectSnapshot;
use crate::file_store::validate::EpicId;
use crate::runtime::RunOwner;
use crate::server::AppState;
use crate::server::api::request_run::stop_owner_run;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{indexed_view, parse_project_id};

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/run",
            get(get_run).post(start_run),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/run/stop",
            post(stop_run),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/run/summary",
            get(super::summary::get_summary),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/run/log",
            get(crate::server::api::run_log::epic_run_log),
        )
}

pub(super) fn parse(raw_project: &str, raw_epic: &str) -> Result<(ProjectId, EpicId), CliError> {
    Ok((parse_project_id(raw_project)?, EpicId::normalize(raw_epic)?))
}

pub(super) fn runtime_failure(error: crate::runtime::RuntimeError) -> CliError {
    CliError::DatabaseError {
        reason: error.to_string(),
    }
}

/// A person runs the epic: what the recovery counted for it starts again.
fn person_acted(state: &AppState, project: &ProjectId, epic: &EpicId) {
    if let Ok(Some(row)) = state
        .runtime
        .store
        .epic_run(project.as_str(), epic.as_str())
    {
        crate::server::recovery::person_acted_on(state, project, &RunOwner::Epic(row.run_key));
    }
}

/// The epic's run as the board shows it.
pub(crate) fn view(state: &AppState, project: &ProjectId, epic: &EpicId) -> Result<View, CliError> {
    let files = FileStore::open(&state.shared);
    let facts = gather(&files, project, epic)?;
    view_of(state, &files, project, epic, &facts)
}

/// [`view`] from a board read already made (see [`FileStore::board_of`]), so the project's files
/// are not read again.
pub(crate) fn view_in(
    state: &AppState,
    board: &ProjectSnapshot,
    epic: &EpicId,
) -> Result<View, CliError> {
    let files = FileStore::open(&state.shared);
    let facts = gather_from(board, epic)?;
    view_of(state, &files, &board.project.id, epic, &facts)
}

/// The epic's run as the board shows it, from the facts of its cards.
fn view_of(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    epic: &EpicId,
    facts: &Facts,
) -> Result<View, CliError> {
    let row = state
        .runtime
        .store
        .epic_run(project.as_str(), epic.as_str())
        .map_err(runtime_failure)?;
    let EpicAgent { agent, .. } = epic_agent(files, project, facts, None)?;
    // A key given to an epic whose start was refused is not a run: `has_run` says a run exists.
    let (run, has_run) = match &row {
        Some(row) => {
            let run = state
                .runtime
                .store
                .board_run_state_of(project.as_str(), &RunOwner::Epic(row.run_key))
                .map_err(runtime_failure)?;
            let judged = match run.state {
                "queued" | "running" => Run::Active,
                "ended" => Run::Ended {
                    exit_code: run.exit_code,
                    stopped: run.stopped,
                },
                _ => Run::None,
            };
            (judged, run.work_id.is_some())
        }
        None => (Run::None, false),
    };
    let (state_name, stop) = judge(facts, agent, run);
    let remaining = facts.remaining();
    Ok(View {
        state: state_name,
        stop,
        current_task_id: (state_name == "running")
            .then(|| remaining.first().copied())
            .flatten(),
        remaining_task_ids: remaining,
        has_run,
    })
}

pub(super) async fn blocking<T: Send + 'static>(
    state: &Arc<AppState>,
    work: impl FnOnce(&AppState) -> Result<T, CliError> + Send + 'static,
) -> Result<T, CliError> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || work(&state))
        .await
        .map_err(|e| CliError::DatabaseError {
            reason: format!("The epic run task failed: {e}"),
        })?
}

async fn get_run(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return runtime_error_response(&error),
    };
    // The board beside the epic asks for this often: it is read from the index the Summary is
    // made from, not from the files, which would take the project's lock for the whole read.
    match blocking(&state, move |state| {
        let read = indexed_view(state, &project)?;
        view_in(
            state,
            &FileStore::open(&state.shared).board_of(&read),
            &epic,
        )
    })
    .await
    {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => runtime_error_response(&error),
    }
}

/// Start the run, or continue the stopped one in its saved session, with the agent a person chose
/// (`agentId`) and a message for it (`note`). A note for a run in progress is typed into its
/// session; any other start of a run in progress is refused, so pressing twice starts nothing
/// twice.
async fn start_run(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
    body: axum::body::Bytes,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return runtime_error_response(&error),
    };
    let wanted: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let text = |key: &str| {
        wanted
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let (agent, note) = (text("agentId"), text("note"));
    let result = blocking(&state, move |state| {
        let ask = Ask {
            agent: agent.as_deref(),
            note: note.as_deref(),
            recovery: None,
        };
        // A person started the run: what the board counted against it starts again.
        person_acted(state, &project, &epic);
        let started = match start(state, &project, &epic, ask) {
            Ok(started) => started,
            Err(StartFail::Cli(error)) => return Err(error),
            Err(StartFail::Runtime(error)) => return Err(runtime_failure(error)),
            Err(StartFail::Refused(reason)) => return Ok(Err(reason)),
        };
        state.runtime.notify("epic_run", None, None);
        let status = match started {
            Started::Live => StatusCode::OK,
            Started::Run => StatusCode::ACCEPTED,
        };
        view(state, &project, &epic).map(|body| Ok((status, body)))
    })
    .await;
    match result {
        Ok(Ok((status, body))) => json_response(status, &body),
        Ok(Err(reason)) => json_response(StatusCode::CONFLICT, &json!({ "error": reason })),
        Err(error) => runtime_error_response(&error),
    }
}

/// Stop the epic's session. The epic's cards stay as they are; running again continues the same
/// session.
async fn stop_run(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return runtime_error_response(&error),
    };
    let (p, e) = (project.clone(), epic.clone());
    let stopped = blocking(&state, move |state| {
        let Some(row) = state
            .runtime
            .store
            .epic_run(p.as_str(), e.as_str())
            .map_err(runtime_failure)?
        else {
            return Ok(Ok(false));
        };
        let owner = RunOwner::Epic(row.run_key);
        crate::server::recovery::person_acted_on(state, &p, &owner);
        Ok(stop_owner_run(state, &p, &owner))
    })
    .await;
    match stopped {
        Ok(Ok(_)) => {}
        Ok(Err(reason)) => return json_response(StatusCode::CONFLICT, &json!({ "error": reason })),
        Err(error) => return runtime_error_response(&error),
    }
    state.runtime.notify("epic_run", None, None);
    match blocking(&state, move |state| view(state, &project, &epic)).await {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => runtime_error_response(&error),
    }
}
