use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use super::board_run_start::{Order, Refusal, StartError, StartOptions, start_card_run_with};
use super::parse_task_id;
use super::rap::rap_error;
use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::rap::WorkId;
use crate::rap::scheduler::{ExternalId, Hold, Provider};
use crate::server::AppState;
use crate::server::response::rap_error_response;
use crate::server::store::parse_project_id;

/// Maps an agent's tool name to the RAP provider that runs it; `None` for no tool or an
/// unknown one.
pub(crate) fn provider_for_tool(shared: &Path, tool: Option<&str>) -> Option<Provider> {
    match tool? {
        "claude-code" => Some(Provider::ClaudeCode),
        "codex" => Some(Provider::Codex),
        other => {
            // An external provider counts only while it is registered.
            let slug = other.strip_prefix(crate::providers::TOOL_PREFIX)?;
            crate::providers::load_from(&crate::providers::path_near(shared))
                .providers
                .iter()
                .find(|p| p.id == slug)
                .map(|p| Provider::External(ExternalId::new(&p.id)))
        }
    }
}

/// Bridges an existing board task into `rap.db`, authorizes direct execution, and
/// queues it for immediate single-item dispatch.
pub(super) async fn run_board_task(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, raw_id)): AxumPath<(String, String)>,
    body: axum::body::Bytes,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return rap_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    // `{"ignoreOrder": true}` is a person's choice to run the card before the cards that come
    // first in its epic; it is recorded in the card's history.
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let ignore = body
        .get("ignoreOrder")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let order = if ignore { Order::Ignore } else { Order::Keep };
    // `{"agentId": "A-2"}` is a person's choice of the agent that runs the card this time.
    let agent = body
        .get("agentId")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let started = tokio::task::spawn_blocking(move || {
        let options = StartOptions {
            queue_when_busy: true,
            order,
            agent: agent.as_deref(),
            recovery: None,
        };
        let started = start_card_run_with(&state, &project_id, task_id, &options);
        if ignore && started.is_ok() {
            note_out_of_order(&state, &project_id, task_id);
        }
        started
    })
    .await;
    match started {
        Ok(Ok(work_id)) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "workId": work_id.0, "queued": true })),
        )
            .into_response(),
        Ok(Err(StartError::Cli(error))) => rap_error_response(&error),
        Ok(Err(StartError::Rap(error))) => rap_error(error),
        Ok(Err(StartError::Refused {
            kind: Refusal::Order(blocker),
            reason,
        })) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": reason,
                "code": "blocked_by_order",
                "blockedBy": blocker,
            })),
        )
            .into_response(),
        Ok(Err(StartError::Refused {
            kind: Refusal::NoAgentForRole,
            reason,
        })) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": reason,
                "code": "no_agent_for_role",
            })),
        )
            .into_response(),
        Ok(Err(StartError::Refused { reason, .. })) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": reason })),
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// Records in the card's history that a person ran it before the cards that come first.
fn note_out_of_order(state: &AppState, project_id: &ProjectId, task_id: i64) {
    let files = FileStore::open(&state.shared);
    let _ = files.add_localized_history(
        project_id,
        task_id,
        "A person ran this card out of the order of its epic.",
        "人が、エピックの順番を無視してこのカードを実行しました。",
        crate::clock::now(),
    );
}

/// Serializes the duplicate check and the enqueue of "Run now" requests.
pub(crate) static RUN_NOW_LOCK: Mutex<()> = Mutex::new(());

/// Why a run cannot start because work for the same task is already queued or running.
pub(crate) fn duplicate_run_blocker(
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

/// The state of the latest run started from the board for a task: `none`, `queued`,
/// `running`, or `ended` with its exit code and any permission denials.
pub(super) async fn board_task_run_state(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, raw_id)): AxumPath<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return rap_error_response(&error),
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
        Ok(run) => {
            // Whether a note could resume the card's session: the chat composer says "send and
            // resume" for a card that has one.
            let saved = matches!(
                state
                    .rap
                    .store
                    .board_saved_session(project_id.as_str(), task_id),
                Ok(Some(_))
            );
            let mut body = serde_json::to_value(&run).unwrap_or_default();
            body["savedSession"] = saved.into();
            if run.state == "queued"
                && let Some(work) = run.work_id
            {
                match state.rap.scheduler.queued_agent_limit(WorkId(work)) {
                    Ok(Some(limit)) => body["agentLimit"] = serde_json::json!(limit),
                    Ok(None) => {}
                    Err(error) => return rap_error(error),
                }
            }
            // The card of the epic's order that keeps this card from running yet, if any.
            let files = FileStore::open(&state.shared);
            body["orderBlockedBy"] =
                crate::server::epic_order::order_blocker(&files, &project_id, task_id)
                    .ok()
                    .flatten()
                    .into();
            // The agent that runs the card now, and why its run stopped (the run state's
            // reason), for the resume bar: it offers the agent first, and another to change to.
            body["agentId"] = files
                .task(&project_id, task_id)
                .ok()
                .and_then(|task| task.agent_id)
                .into();
            body["reason"] = state
                .run_states
                .project(project_id.as_str())
                .cards
                .get(&task_id)
                .and_then(|info| info.reason)
                .map(crate::domain::RunReason::as_str)
                .into();
            Json(body).into_response()
        }
        Err(error) => rap_error(error),
    }
}

/// Why a run cannot start now: a running session holds the slot or workspace (`Busy`, so the
/// run can wait its turn), or something else stops it and waiting would not help (`Refused`).
pub(crate) enum RunBlock {
    Busy(String),
    Refused(String),
}

impl RunBlock {
    pub(crate) fn into_reason(self) -> String {
        match self {
            RunBlock::Busy(reason) | RunBlock::Refused(reason) => reason,
        }
    }
}

/// When the usage limit of `provider` ends (Unix seconds), while it holds at `now`.
pub(crate) fn provider_limited_until(
    state: &AppState,
    provider: Provider,
    now: i64,
) -> Option<i64> {
    let provider = provider.as_str();
    let retry_at: Option<i64> = state
        .rap
        .store
        .read(|conn| {
            use rusqlite::OptionalExtension;
            Ok(conn
                .query_row(
                    "SELECT retry_at FROM scheduler_provider_wait WHERE provider = ?1",
                    [provider],
                    |row| row.get(0),
                )
                .optional()?)
        })
        .ok()
        .flatten();
    retry_at.filter(|until| *until > now)
}

/// The agent, workspace, and provider checks of a manual run.
pub(crate) fn run_blocker(
    state: &AppState,
    workspace: &Path,
    provider: Provider,
    agent: (&ProjectId, &str),
    now: i64,
) -> Option<RunBlock> {
    let canonical = std::fs::canonicalize(workspace).ok()?;
    let provider_str = provider.as_str();
    if let Some(until) = provider_limited_until(state, provider, now) {
        return Some(RunBlock::Refused(format!(
            "Provider {provider_str} is rate-limited until unix {until}."
        )));
    }
    match state.rap.scheduler.run_hold(agent.0, agent.1, &canonical) {
        Ok(Some(Hold::Capacity(reason))) => return Some(RunBlock::Busy(reason)),
        Ok(Some(Hold::Reserved(reason))) => return Some(RunBlock::Refused(reason)),
        Ok(None) => {}
        Err(_) => return None,
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_name_maps_to_its_provider() {
        let home = tempfile::tempdir().unwrap();
        let shared = home.path().join("shared");
        std::fs::write(
            home.path().join("providers.json"),
            r#"[{"id":"example-agent","command":"x"}]"#,
        )
        .unwrap();
        assert_eq!(
            provider_for_tool(&shared, Some("claude-code")),
            Some(Provider::ClaudeCode)
        );
        assert_eq!(
            provider_for_tool(&shared, Some("codex")),
            Some(Provider::Codex)
        );
        let external = Provider::External(ExternalId::new("example-agent"));
        assert_eq!(
            provider_for_tool(&shared, Some("external:example-agent")),
            Some(external)
        );
        assert_eq!(provider_for_tool(&shared, Some("external:missing")), None);
        assert_eq!(provider_for_tool(&shared, Some("other")), None);
        assert_eq!(provider_for_tool(&shared, None), None);
    }
}
