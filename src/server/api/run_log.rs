//! `GET /api/projects/{project}/tasks/{id}/run/log`: a card's run log as server-sent events.
//!
//! Without `workId`, the log is the card's whole history: the events of all its runs in order
//! as one numbered sequence, each run opening with a `run_boundary` event (see
//! `run_log/card.rs`). The stream sends `snapshot` first (the newest events up to now, the next
//! number, whether the newest run is live), then one `event` per new provider-neutral event
//! with its number as the SSE `id`, then `end` with the exit code when the run is over.
//! `after=<seq>`, or the `Last-Event-ID` header a browser sends on reconnect, drops every event
//! up to that number, so a reconnect never repeats one. `before=<seq>` answers with plain JSON:
//! the events of the runs before that number, for the screen's "load earlier runs".
//! `workId=<n>` reads exactly one run, numbered from 0.
//!
//! Like every other board read, the route is open to the local entrance behind the Host check
//! only: the write guard asks for the page token on changes, not on reads. The phone entrance
//! asks for its session on every `/api/` route (see the entrance routes).

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use tokio_stream::wrappers::ReceiverStream;

mod card;
pub(crate) mod handoff;
mod read;

use super::parse_task_id;
use crate::error::CliError;
use crate::server::AppState;
use crate::server::response::{json_response, runtime_error, runtime_error_response};
use crate::server::store::{parse_project_id, with_files};
use crate::system::run_log::source::RunLogState;
use crate::system::{runs::RunOwner, store::RuntimeStore, store::WorkId};
use card::Ctx;
use read::{Follower, Out, Ring, SNAPSHOT_LIMIT, send, setup_event};

/// How often the output file is looked at for new lines.
const POLL: Duration = Duration::from_millis(250);
const KEEP_ALIVE: Duration = Duration::from_secs(15);

#[derive(Deserialize)]
pub(crate) struct LogQuery {
    after: Option<u64>,
    before: Option<u64>,
    #[serde(rename = "workId")]
    work_id: Option<i64>,
}

fn not_found(reason: &str) -> Response {
    runtime_error_response(&CliError::RecordNotFound {
        reason: reason.to_owned(),
    })
}

/// The event number a stream goes on after: `after`, or else the `Last-Event-ID` a browser sends
/// on reconnect. A header that is not a number is refused.
fn after_of(headers: &HeaderMap, after: Option<u64>) -> Result<Option<u64>, Box<Response>> {
    if after.is_some() {
        return Ok(after);
    }
    let Some(value) = headers.get("last-event-id") else {
        return Ok(None);
    };
    match value.to_str().ok().and_then(|v| v.trim().parse().ok()) {
        Some(after) => Ok(Some(after)),
        None => Err(Box::new(runtime_error_response(
            &CliError::RequestInvalid {
                reason: "Last-Event-ID is not an event number.".to_owned(),
            },
        ))),
    }
}

/// `GET /api/projects/{project}/messages/{id}/run/log`: the log of a request's planning run,
/// the events of all its runs in order, like a card's whole log.
pub(super) async fn request_run_log(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, id)): Path<(String, String)>,
    Query(query): Query<LogQuery>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let after = match after_of(&headers, query.after) {
        Ok(after) => after,
        Err(response) => return *response,
    };
    let (check, request) = (project.clone(), id.clone());
    if let Err(error) = with_files(&state, move |store| store.message(&check, &request)).await {
        return runtime_error_response(&error);
    }
    owner_log(&state, &project, RunOwner::Request(id), after, query.before).await
}

/// `GET /api/projects/{project}/epics/{epic}/run/log`: the log of an epic's run, the events of
/// all its runs in order, like a card's whole log. The epic's run is the same whichever cards are
/// done, so the log is too.
pub(crate) async fn epic_run_log(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
    Query(query): Query<LogQuery>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let epic = match crate::business::store::validate::EpicId::normalize(&raw_epic) {
        Ok(epic) => epic,
        Err(error) => return runtime_error_response(&error),
    };
    let after = match after_of(&headers, query.after) {
        Ok(after) => after,
        Err(response) => return *response,
    };
    let row = match state
        .runtime
        .store
        .epic_run(project.as_str(), epic.as_str())
    {
        Ok(Some(row)) => row,
        Ok(None) => return not_found("This epic has not run."),
        Err(error) => return runtime_error(error),
    };
    owner_log(
        &state,
        &project,
        RunOwner::Epic(row.run_key),
        after,
        query.before,
    )
    .await
}

/// The whole log of an owner that has no card: the events of all its runs in order, or the runs
/// before `before`.
async fn owner_log(
    state: &AppState,
    project: &crate::domain::ProjectId,
    owner: RunOwner,
    after: Option<u64>,
    before: Option<u64>,
) -> Response {
    let ctx = Ctx {
        store: state.runtime.store.clone(),
        project: project.as_str().to_owned(),
        owner,
        dir: crate::system::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs")),
        lang: crate::foundation::lang::saved_lang(&state.shared),
        notes: Vec::new(),
    };
    if let Some(before) = before {
        let body = tokio::task::spawn_blocking(move || card::earlier(&ctx, before))
            .await
            .unwrap_or_default();
        return json_response(StatusCode::OK, &body);
    }
    let (tx, rx) = tokio::sync::mpsc::channel(256);
    tokio::task::spawn_blocking(move || card::follow_card(&ctx, after, &tx));
    stream(rx)
}

/// `GET /api/projects/{project}/tasks/{id}/run/log`.
pub(super) async fn run_log(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    Query(query): Query<LogQuery>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let after = match after_of(&headers, query.after) {
        Ok(after) => after,
        Err(response) => return *response,
    };
    let check = project.clone();
    // The card's notes, whose planning runs the card's log shows with its own runs.
    let notes = match with_files(&state, move |store| {
        store.task(&check, task_id)?;
        Ok(store
            .card_notes(&check, task_id)
            .unwrap_or_default()
            .into_iter()
            .map(|note| note.id)
            .collect::<Vec<_>>())
    })
    .await
    {
        Ok(notes) => notes,
        Err(error) => return runtime_error_response(&error),
    };
    let store = state.runtime.store.clone(); // RuntimeStore is a cheap handle
    let lang = crate::foundation::lang::saved_lang(&state.shared);
    let dir = crate::system::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
    let Some(work) = query.work_id else {
        let ctx = Ctx {
            store,
            project: project.as_str().to_owned(),
            owner: RunOwner::Card(task_id),
            dir,
            lang,
            notes,
        };
        if let Some(before) = query.before {
            let body = tokio::task::spawn_blocking(move || card::earlier(&ctx, before))
                .await
                .unwrap_or_default();
            return json_response(StatusCode::OK, &body);
        }
        let (tx, rx) = tokio::sync::mpsc::channel(256);
        // Reading files and the database blocks, so it runs off the async runtime. It stops
        // when the client has gone: a send then fails, and an idle loop sees the closed channel.
        tokio::task::spawn_blocking(move || card::follow_card(&ctx, after, &tx));
        return stream(rx);
    };
    let work = match store.board_run_of(WorkId(work)) {
        Ok(Some((owner, task))) if owner == project.as_str() && task == task_id => WorkId(work),
        Ok(_) => return not_found("That run does not belong to this card."),
        Err(error) => return runtime_error(error),
    };
    let (tx, rx) = tokio::sync::mpsc::channel(256);
    let tail = Follower::new(dir, 0).with_lang(lang);
    tokio::task::spawn_blocking(move || follow(&store, work, tail, after, &tx));
    stream(rx)
}

fn stream(
    rx: tokio::sync::mpsc::Receiver<Result<axum::response::sse::Event, std::convert::Infallible>>,
) -> Response {
    Sse::new(ReceiverStream::new(rx))
        .keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
        .into_response()
}

fn state_of(store: &RuntimeStore, work: WorkId) -> Option<RunLogState> {
    store.run_log_state(work).ok().flatten()
}

/// The log of one run, numbered from 0.
fn follow(store: &RuntimeStore, work: WorkId, mut tail: Follower, after: Option<u64>, tx: &Out) {
    let wanted =
        |event: &crate::system::run_log::LogEvent| after.is_none_or(|after| event.seq > after);
    let Some(mut state) = state_of(store, work) else {
        return;
    };
    let mut ring = Ring::new(SNAPSHOT_LIMIT);
    // What the project's setup command printed in the card's new worktree comes first.
    let event = store
        .board_run_of(work)
        .ok()
        .flatten()
        .and_then(|(project, task)| setup_event(store, &project, task, tail.lang));
    if let Some(event) = event {
        tail.next_seq = 1;
        if wanted(&event) {
            ring.push(event);
        }
    }
    tail.advance(&state.attempts, !state.live, &mut |event| {
        if wanted(&event) {
            ring.push(event);
        }
    });
    let mut snapshot = serde_json::json!({
        "workId": work.0,
        "events": ring.events,
        "nextSeq": tail.next_seq,
        "live": state.live,
    });
    if ring.omitted > 0 {
        snapshot["omittedBefore"] = ring.omitted.into();
    }
    if !send(tx, "snapshot", None, &snapshot) {
        return;
    }
    while state.live {
        std::thread::sleep(POLL);
        if tx.is_closed() {
            return;
        }
        let Some(fresh) = state_of(store, work) else {
            return;
        };
        state = fresh;
        let mut open = true;
        tail.advance(&state.attempts, !state.live, &mut |event| {
            if open && wanted(&event) {
                let seq = event.seq;
                let data = serde_json::to_value(&event).unwrap_or_default();
                open = send(tx, "event", Some(seq), &data);
            }
        });
        if !open {
            return;
        }
    }
    let mut end = serde_json::json!({ "exitCode": state.exit_code, "endedAt": state.ended_at });
    if let Some(usage) = card::run_usage(store, work.0) {
        end["usage"] = usage;
    }
    send(tx, "end", None, &end);
}
