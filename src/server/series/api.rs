//! `GET`, `POST …/start` and `POST …/stop` of `/api/projects/{project}/epics/{epic}/series`.
//! Pressing start is the consent: nothing asks again. Only the board page may call the two
//! POST routes (the write guard refuses a call without the page's token).

use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use serde_json::json;

use super::decide::{Run, decide, waits_for_slot};
use super::driver::{SERIES_LOCK, now_secs, step};
use super::facts::gather;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::validate::EpicId;
use crate::rap::{EpicSeries, SeriesStop};
use crate::server::AppState;
use crate::server::response::{json_response, rap_error_response};
use crate::server::store::parse_project_id;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/series",
            get(get_series),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/series/start",
            post(start_series),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/series/stop",
            post(stop_series),
        )
}

fn parse(raw_project: &str, raw_epic: &str) -> Result<(ProjectId, EpicId), CliError> {
    Ok((parse_project_id(raw_project)?, EpicId::normalize(raw_epic)?))
}

fn rap_failure(error: crate::rap::RapError) -> CliError {
    CliError::DatabaseError {
        reason: error.to_string(),
    }
}

/// The series as the board shows it: its state, the reason it stopped, what is running, and the
/// card it starts next.
fn view(
    state: &AppState,
    project: &ProjectId,
    epic: &EpicId,
) -> Result<serde_json::Value, CliError> {
    let stored = state
        .rap
        .store
        .epic_series(project.as_str(), epic.as_str())
        .map_err(rap_failure)?;
    let files = FileStore::open(&state.shared);
    let facts = gather(&files, &state.rap.store, project, epic)?;
    let started = stored
        .as_ref()
        .map(|s| s.started.iter().copied().collect())
        .unwrap_or_default();
    let decision = decide(&facts.waves, &facts.cards, &started);
    let active: Vec<i64> = facts
        .cards
        .iter()
        .filter(|(_, card)| card.run == Run::Active)
        .map(|(id, _)| *id)
        .collect();
    let mut active = active;
    active.sort_unstable();
    let status = match &stored {
        None => "idle",
        Some(series) if series.running => "running",
        Some(_) => "stopped",
    };
    let slots = state
        .rap
        .scheduler
        .in_flight()
        .ok()
        .zip(state.rap.scheduler.settings().ok());
    let waiting_for_slot = slots.is_some_and(|(in_flight, settings)| {
        waits_for_slot(
            status == "running",
            decision.start.first().copied(),
            in_flight.len(),
            settings.max_sessions.get() as usize,
        )
    });
    Ok(json!({
        "state": status,
        "waitingForSlot": waiting_for_slot,
        "stop": stored.as_ref().and_then(|s| s.stop.clone()),
        "nextTaskId": decision.start.first(),
        "activeTaskIds": active,
        "startedTaskIds": stored.as_ref().map(|s| s.started.clone()).unwrap_or_default(),
        "updatedAt": stored.as_ref().map(|s| s.updated_at),
    }))
}

async fn blocking<T: Send + 'static>(
    state: &Arc<AppState>,
    work: impl FnOnce(&AppState) -> Result<T, CliError> + Send + 'static,
) -> Result<T, CliError> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || work(&state))
        .await
        .map_err(|e| CliError::DatabaseError {
            reason: format!("The series task failed: {e}"),
        })?
}

async fn get_series(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    match blocking(&state, move |state| view(state, &project, &epic)).await {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => rap_error_response(&error),
    }
}

/// Start the series, or continue a stopped one. A running series is left as it is, so pressing
/// twice starts nothing twice.
async fn start_series(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    let result = blocking(&state, move |state| {
        let _guard = SERIES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // The epic must exist; the view reads it.
        view(state, &project, &epic)?;
        let stored = state
            .rap
            .store
            .epic_series(project.as_str(), epic.as_str())
            .map_err(rap_failure)?;
        let mut series = match stored {
            Some(series) if series.running => return view(state, &project, &epic),
            Some(series) => resume(series),
            None => EpicSeries {
                project_id: project.to_string(),
                epic_id: epic.as_str().to_owned(),
                running: true,
                started: Vec::new(),
                stop: None,
                updated_at: now_secs(),
            },
        };
        state
            .rap
            .store
            .save_epic_series(&series)
            .map_err(rap_failure)?;
        step(state, &project, &epic, &mut series)?;
        state.rap.notify("epic_series", None, None);
        view(state, &project, &epic)
    })
    .await;
    match result {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => rap_error_response(&error),
    }
}

/// A stopped series, running again from where it stopped. The card it stopped at is judged
/// anew, so it is tried again; after "nothing left" the series begins afresh.
fn resume(mut series: EpicSeries) -> EpicSeries {
    match series.stop.as_ref() {
        Some(stop) if stop.kind == "nothing_left" => series.started.clear(),
        Some(SeriesStop {
            task_id: Some(id), ..
        }) => series.started.retain(|started| started != id),
        _ => {}
    }
    series.running = true;
    series.stop = None;
    series.updated_at = now_secs();
    series
}

/// Stop the whole series: mark it stopped, then stop the cards it has running.
async fn stop_series(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    let (p, e) = (project.clone(), epic.clone());
    let running = blocking(&state, move |state| {
        let _guard = SERIES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut series) = state
            .rap
            .store
            .epic_series(p.as_str(), e.as_str())
            .map_err(rap_failure)?
        else {
            return Ok(Vec::new());
        };
        // The mark comes first, so the driver starts nothing while the runs are stopped.
        series.running = false;
        series.stop = Some(SeriesStop {
            kind: "person".to_owned(),
            task_id: None,
            message: "A person stopped the series.".to_owned(),
        });
        series.updated_at = now_secs();
        state
            .rap
            .store
            .save_epic_series(&series)
            .map_err(rap_failure)?;
        let mut cards = Vec::new();
        for id in &series.started {
            let run = state
                .rap
                .store
                .board_run_state(p.as_str(), *id)
                .map_err(rap_failure)?;
            if matches!(run.state, "queued" | "running") {
                cards.push(*id);
            }
        }
        Ok(cards)
    })
    .await;
    let cards = match running {
        Ok(cards) => cards,
        Err(error) => return rap_error_response(&error),
    };
    for id in cards {
        let _ = crate::server::api::run_stop::stop_card_run(&state, &headers, &project, id).await;
    }
    state.rap.notify("epic_series", None, None);
    match blocking(&state, move |state| view(state, &project, &epic)).await {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => rap_error_response(&error),
    }
}
