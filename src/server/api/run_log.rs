//! `GET /api/projects/{project}/tasks/{id}/run/log`: a card's run log as server-sent events.
//!
//! The stream sends `snapshot` first (the newest events up to now, the next number, whether the
//! run is live), then one `event` per new provider-neutral event with its number as the SSE
//! `id`, then `end` with the exit code when the run is over. `after=<seq>`, or the
//! `Last-Event-ID` header a browser sends on reconnect, drops every event up to that number, so
//! a reconnect never repeats one. `workId=<n>` reads an earlier run of the same card.
//!
//! Like every other board read, the route is open to the local entrance behind the Host check
//! only: the write guard asks for the page token on changes, not on reads. The phone entrance
//! asks for its session on every `/api/` route (see the entrance routes).

use std::collections::VecDeque;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use tokio::sync::mpsc::Sender;
use tokio_stream::wrappers::ReceiverStream;

use super::parse_task_id;
use super::rap::rap_error;
use crate::rap::run_log_source::{LogAttempt, RunLogState};
use crate::rap::runlog::{LogEvent, LogKind, LogProvider, LogStatus, LogTail, notes_path};
use crate::rap::scheduler::output_path;
use crate::rap::{RapStore, WorkId};
use crate::server::AppState;
use crate::server::response::{json_response, rap_error_response};
use crate::server::store::{parse_project_id, with_files};

/// The newest events a snapshot carries; older ones are counted in `omittedBefore`.
const SNAPSHOT_LIMIT: usize = 2000;
/// How often the output file is looked at for new lines.
const POLL: Duration = Duration::from_millis(250);
const KEEP_ALIVE: Duration = Duration::from_secs(15);

#[derive(Deserialize)]
pub(super) struct LogQuery {
    after: Option<u64>,
    #[serde(rename = "workId")]
    work_id: Option<i64>,
}

type Out = Sender<Result<Event, Infallible>>;

fn not_found(reason: &str) -> Response {
    json_response(
        StatusCode::NOT_FOUND,
        &serde_json::json!({ "error": reason }),
    )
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
        Err(error) => return rap_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let after = match query.after {
        Some(after) => Some(after),
        None => match headers.get("last-event-id") {
            None => None,
            Some(value) => match value.to_str().ok().and_then(|v| v.trim().parse().ok()) {
                Some(after) => Some(after),
                None => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &serde_json::json!({ "error": "Last-Event-ID is not an event number." }),
                    );
                }
            },
        },
    };
    let check = project.clone();
    if let Err(error) = with_files(&state, move |store| store.task(&check, task_id)).await {
        return rap_error_response(&error);
    }
    let store = state.rap.store.clone(); // RapStore is a cheap handle
    let work = match query.work_id {
        Some(id) => match store.board_run_of(WorkId(id)) {
            Ok(Some((owner, task))) if owner == project.as_str() && task == task_id => WorkId(id),
            Ok(_) => return not_found("That run does not belong to this card."),
            Err(error) => return rap_error(error),
        },
        None => match store.board_run_state(project.as_str(), task_id) {
            Ok(run) => match run.work_id {
                Some(id) => WorkId(id),
                None => return not_found("This card has no run."),
            },
            Err(error) => return rap_error(error),
        },
    };
    let dir = crate::mode::data_dir_of(&state.shared).join("rap-logs");
    let (tx, rx) = tokio::sync::mpsc::channel(256);
    // Reading files and the database blocks, so it runs off the async runtime. It stops when
    // the client has gone: a send then fails, and an idle loop sees the closed channel.
    tokio::task::spawn_blocking(move || follow(&store, work, &dir, after, &tx));
    Sse::new(ReceiverStream::new(rx))
        .keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
        .into_response()
}

/// Reads the attempts of one run in order and numbers their events as one sequence.
struct Follower {
    dir: PathBuf,
    index: usize,
    next_seq: u64,
    tail: Option<LogTail>,
}

impl Follower {
    fn provider(attempt: &LogAttempt) -> LogProvider {
        if attempt.provider == "codex" {
            LogProvider::Codex
        } else {
            LogProvider::Claude
        }
    }

    /// Hands over every event the files gained. With `last`, the run is over, so an unfinished
    /// last line counts as a line.
    fn advance(&mut self, attempts: &[LogAttempt], last: bool, each: &mut impl FnMut(LogEvent)) {
        while let Some(attempt) = attempts.get(self.index) {
            let tail = self.tail.get_or_insert_with(|| {
                LogTail::starting_at(
                    output_path(&self.dir, attempt.attempt_id),
                    Self::provider(attempt),
                    self.next_seq,
                )
                .with_notes(notes_path(&self.dir, attempt.attempt_id))
            });
            let _ = tail.poll_each(&mut *each);
            let more = self.index + 1 < attempts.len();
            if more || last {
                tail.finish(&mut *each);
            }
            self.next_seq = tail.next_seq();
            if !more {
                return;
            }
            self.index += 1;
            self.tail = None;
        }
    }
}

fn send(tx: &Out, name: &str, id: Option<u64>, data: &serde_json::Value) -> bool {
    let mut event = Event::default().event(name).data(data.to_string());
    if let Some(id) = id {
        event = event.id(id.to_string());
    }
    tx.blocking_send(Ok(event)).is_ok()
}

fn state_of(store: &RapStore, work: WorkId) -> Option<RunLogState> {
    store.run_log_state(work).ok().flatten()
}

/// The first event of a card's log when its worktree was seeded or set up: a status row whose
/// detail is the end of the output, an error when the setup command did not succeed.
fn setup_event(store: &RapStore, work: WorkId) -> Option<LogEvent> {
    let (project, task) = store.board_run_of(work).ok().flatten()?;
    let row = store.worktree_of(&project, task).ok().flatten()?;
    if row.setup_log.trim().is_empty() {
        return None;
    }
    let mut event = LogEvent::new(LogKind::Status, None);
    event.status = Some(if row.setup_exit.is_some_and(|code| code != 0) {
        LogStatus::Error
    } else {
        LogStatus::Started
    });
    event.detail = Some(format!("Worktree setup\n{}", row.setup_log.trim()));
    Some(event)
}

fn follow(store: &RapStore, work: WorkId, dir: &std::path::Path, after: Option<u64>, tx: &Out) {
    let wanted = |event: &LogEvent| after.is_none_or(|after| event.seq > after);
    let mut follower = Follower {
        dir: dir.to_path_buf(),
        index: 0,
        next_seq: 0,
        tail: None,
    };
    let Some(mut state) = state_of(store, work) else {
        return;
    };
    let mut newest: VecDeque<LogEvent> = VecDeque::new();
    let mut omitted = 0_usize;
    // What the project's setup command printed in the card's new worktree comes first.
    if let Some(event) = setup_event(store, work) {
        follower.next_seq = 1;
        if wanted(&event) {
            newest.push_back(event);
        }
    }
    follower.advance(&state.attempts, !state.live, &mut |event| {
        if !wanted(&event) {
            return;
        }
        if newest.len() == SNAPSHOT_LIMIT {
            newest.pop_front();
            omitted += 1;
        }
        newest.push_back(event);
    });
    let mut snapshot = serde_json::json!({
        "workId": work.0,
        "events": newest,
        "nextSeq": follower.next_seq,
        "live": state.live,
    });
    if omitted > 0 {
        snapshot["omittedBefore"] = omitted.into();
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
        follower.advance(&state.attempts, !state.live, &mut |event| {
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
    let end = serde_json::json!({ "exitCode": state.exit_code, "endedAt": state.ended_at });
    send(tx, "end", None, &end);
}
