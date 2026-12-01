//! `GET /api/events`: server-sent events.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::wrappers::errors::BroadcastStreamRecvError;
use tokio_stream::{Stream, StreamExt};

use super::AppState;
use super::change_feed::{ChangeFeed, resync_data};
use super::preferences::Preferences;
use super::web_assets::APP_BUILD_ID;
use crate::domain::ProjectId;

/// How often an idle connection gets a comment line, so proxies and browsers
/// keep it open.
const KEEP_ALIVE: Duration = Duration::from_secs(15);

/// The header a command that waits sends with its stream request, so that its
/// stream is not taken for a board page in a browser.
pub(crate) const WAITING_COMMAND_HEADER: &str = crate::header_name!("wait");

/// `ready` right after connecting, carrying the board's build ID, then
/// `changed` for every change, with the project, the changed resources and their facets, the
/// server start's `instanceId` and the running number `seq`. A page whose own build ID differs
/// reloads.
///
/// The subscription is made before the response starts, so a change that
/// happens after the client sees `ready` is never missed. A client that lags
/// behind gets `resync`, which asks it to fetch everything again.
pub(crate) async fn events(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let feed = state.changed.clone();
    let changes = BroadcastStream::new(feed.subscribe())
        .map(move |received| Ok(change_event(&feed, received)));
    let store = state.preferences.clone();
    let preferences =
        BroadcastStream::new(state.preferences_changed.subscribe()).map(move |saved| {
            // A lagged notice is replaced by the value that is saved now.
            let prefs = saved.unwrap_or_else(|_| store.load());
            Ok(preference_event(&prefs))
        });
    // A lagged notice may have named any project, so it asks for every project's Docs.
    let docs = BroadcastStream::new(state.docs_changed.subscribe())
        .map(|project| Ok(docs_event(project.unwrap_or(None).as_ref())));
    // The CLI changes a mode in another process, so the stream compares the saved modes now and
    // then and tells the board of each difference.
    let modes = mode_events(crate::mode::data_dir_of(&state.shared));
    // The stream is use for as long as it is open, so an automatic server keeps running.
    let board = !headers.contains_key(WAITING_COMMAND_HEADER);
    let held = state.activity.open_stream(board);
    let stream = tokio_stream::once(Ok(Event::default()
        .event("ready")
        .data(format!(r#"{{"build":"{APP_BUILD_ID}"}}"#))))
    .chain(changes.merge(preferences).merge(docs).merge(modes))
    .map(move |event| {
        let _ = &held;
        event
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
}

/// `preferences` carries the saved language and theme, the same JSON as the
/// `GET` answer. It is never `changed`, so the board is not refetched.
fn preference_event(prefs: &Preferences) -> Event {
    let data = serde_json::to_string(prefs).unwrap_or_else(|_| "{}".to_string());
    Event::default().event("preferences").data(data)
}

/// `docs` says that files in a project's Docs changed: `{"projectId": "…"}`, or
/// `{"projectId": null}` when any project's Docs may have. It is never `changed`:
/// the Docs are not board data, so the board's `seq` and versions do not move.
fn docs_event(project: Option<&ProjectId>) -> Event {
    let data = serde_json::json!({ "projectId": project }).to_string();
    Event::default().event("docs").data(data)
}

/// The SSE event of one received change: `changed`, or `resync` when the stream fell behind.
pub(crate) fn change_event(
    feed: &ChangeFeed,
    received: Result<std::sync::Arc<super::change_feed::ChangeEvent>, BroadcastStreamRecvError>,
) -> Event {
    let (name, data) = change_payload(feed, received);
    Event::default().event(name).data(data)
}

/// The name and the JSON data of the event for one received change.
fn change_payload(
    feed: &ChangeFeed,
    received: Result<std::sync::Arc<super::change_feed::ChangeEvent>, BroadcastStreamRecvError>,
) -> (&'static str, String) {
    match received {
        Ok(event) => (
            "changed",
            serde_json::to_string(&feed.changed(&event)).unwrap_or_else(|_| "{}".into()),
        ),
        Err(BroadcastStreamRecvError::Lagged(_)) => ("resync", resync_data(feed)),
    }
}

/// How often an open stream compares the saved modes with what it last told the board.
const MODE_POLL: Duration = Duration::from_secs(1);

/// `mode` carries the projects whose mode changed since the last look:
/// `{"projects": {"<id>": {"mode": "sleep", "modeSource": "schedule", ...}}}`, the same JSON as
/// `GET /api/projects/{id}/mode`. A project whose entry is gone is sparring. The look includes the
/// clock, so the start and end of a daily window are announced although no file changed. Nothing is
/// sent for the state at connection time: the board reads it with `GET`.
fn mode_events(data_dir: std::path::PathBuf) -> impl Stream<Item = Result<Event, Infallible>> {
    let shared = data_dir.join("shared");
    let mut known = crate::mode::api_json_all(&data_dir, &chrono::Local::now());
    // Projects not asleep that may still hold questions: all of them when the stream starts.
    let mut pending: std::collections::BTreeSet<String> = known.keys().cloned().collect();
    tokio_stream::wrappers::IntervalStream::new(tokio::time::interval(MODE_POLL)).filter_map(
        move |_| {
            let mut now = crate::mode::api_json_all(&data_dir, &chrono::Local::now());
            // A project that left sleep (the daily window ended, or the entry is gone) gets its
            // held questions delivered. A project is checked until its release succeeds, so a
            // transition missed while the board was away, or a failed release, is retried.
            for (id, before) in &known {
                if before["mode"] == "sleep" {
                    pending.insert(id.clone());
                }
            }
            for id in now.keys() {
                if now[id]["mode"] == "sleep" {
                    pending.remove(id);
                }
            }
            pending.retain(|id| {
                if now.get(id).is_some_and(|state| state["mode"] == "sleep") {
                    return false;
                }
                let Ok(project) = id.parse() else {
                    return false;
                };
                crate::mode::release_held(&shared, &project).is_err()
            });
            for (id, state) in now.iter_mut() {
                if state["mode"] == "sleep" {
                    state["heldCount"] = serde_json::json!(crate::mode::held_count(&shared, id));
                }
            }
            let mut changed = serde_json::Map::new();
            for (id, state) in &now {
                if known.get(id) != Some(state) {
                    changed.insert(id.clone(), state.clone());
                }
            }
            for id in known.keys().filter(|id| !now.contains_key(*id)) {
                changed.insert(
                    id.clone(),
                    crate::mode::State::default().api_json(chrono::Local::now()),
                );
            }
            known = now;
            if changed.is_empty() {
                return None;
            }
            let data = serde_json::json!({ "projects": changed }).to_string();
            Some(Ok(Event::default().event("mode").data(data)))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_store::projection::{ChangeSet, Facet, Resource, ResourceChange, ResourceId};

    fn set(task: i64) -> ChangeSet {
        ChangeSet {
            project_id: "0123456789abcdef0123456789abcdef".parse().unwrap(),
            changes: vec![ResourceChange {
                resource: Resource::Task,
                id: ResourceId::Task(task),
                facets: vec![Facet::Summary],
            }],
        }
    }

    #[tokio::test]
    async fn a_stream_that_fell_behind_gets_resync_and_then_the_newest_changes() {
        let feed = ChangeFeed::with_capacity(2);
        let mut stream = BroadcastStream::new(feed.subscribe());
        for task in 1..=5 {
            feed.publish(set(task));
        }
        let lagged = stream.next().await.unwrap();
        let (name, data) = change_payload(&feed, lagged);
        assert_eq!(name, "resync");
        let value: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert_eq!(value["instanceId"], feed.instance_id());
        assert_eq!(value["seq"], 5);
        // The events that were kept follow, numbered as they were.
        let (name, data) = change_payload(&feed, stream.next().await.unwrap());
        assert_eq!(name, "changed");
        let changed: crate::server::contracts::Changed = serde_json::from_str(&data).unwrap();
        assert_eq!(changed.seq, 4);
    }
}
