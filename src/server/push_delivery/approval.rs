//! The notification of a chat that asks for a person's approval: to become an orchestrator, or
//! to write one report to a protected card. The message names neither, so it fits both.
//!
//! The request belongs to the project, not to a card, so it has its own path beside the card
//! events and the summary. It is always urgent: the notification settings, the questions switch
//! included, never hold it, and sleep mode never holds it (the request is stored urgent). A
//! request the board turned away (a session the board started) is stored withdrawn and is never
//! notified. Each device is told once; the ledger remembers it across restarts.

use std::sync::{Arc, Weak};
use std::time::Duration;

use super::deliver::Dispatcher;
use super::message::{Lang, Payload};
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::monitor_connection::contracts::PublicOrigin;

/// How often the task looks for a new request. A request lives ten minutes.
const CHECK_EVERY: Duration = Duration::from_secs(3);

/// The ledger key of one request: the same for every device and every read of it.
pub(super) fn key_of(project: &str, question: &str) -> String {
    format!("approval:{project}:{question}")
}

/// The message of a request. It opens the project, where the decision card waits. `None` when the
/// project id is not one the board makes.
pub(super) fn payload_of(
    project: &str,
    question: &str,
    lang: Lang,
    origin: &PublicOrigin,
) -> Option<Payload> {
    let link = format!("{}&approval={question}", origin.project_link(project)?);
    let (title, body) = match lang {
        Lang::En => (
            "Approval needed",
            "An AI chat is asking for your approval",
        ),
        Lang::Ja => (
            "承認が必要です",
            "AI チャットがあなたの承認を求めています",
        ),
    };
    Some(Payload {
        title: title.to_string(),
        body: body.to_string(),
        path: link.strip_prefix(origin.origin())?.to_string(),
        tag: key_of(project, question),
        urgent: true,
    })
}

/// The requests of a project that wait for a person now.
fn waiting(
    store: &FileStore,
    project: &ProjectId,
    now: chrono::DateTime<chrono::Utc>,
) -> Vec<String> {
    store
        .approval_requests(project)
        .unwrap_or_default()
        .into_iter()
        .filter(|q| q.approval_pending(now))
        .filter(|q| q.approval.as_ref().is_some_and(|a| a.refused.is_none()))
        .map(|q| q.id)
        .collect()
}

/// Follow the project folders and tell the phones about each new request. The task ends with the
/// server.
pub(in crate::server::push_delivery) fn start(weak: Weak<AppState>, dispatcher: Arc<Dispatcher>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(CHECK_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let Some(state) = weak.upgrade() else { return };
            // A request is waited on for its whole life, so one filed while the entrance was
            // down is sent when it comes back (the context carries no address until then).
            let Some(ctx) = super::runtime::context(&state, true) else {
                continue;
            };
            let shared = state.shared.clone();
            let now = (dispatcher.now)();
            let found = tokio::task::spawn_blocking(move || {
                let store = FileStore::open(&shared);
                let projects =
                    std::fs::read_dir(crate::business::store::layout::projects_dir(&shared))
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter_map(|e| e.file_name().into_string().ok())
                        .filter_map(|name| name.parse::<ProjectId>().ok());
                projects
                    .flat_map(|id| {
                        let name = id.to_string();
                        waiting(&store, &id, now)
                            .into_iter()
                            .map(move |q| (name.clone(), q))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            })
            .await
            .unwrap_or_default();
            drop(state);
            for (project, question) in found {
                dispatcher.deliver_approval(&ctx, &project, &question).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::record::{Approval, ApprovalKind};

    const PROJECT: &str = "0123456789abcdef0123456789abcdef";

    fn approval(refused: Option<&str>) -> Approval {
        Approval {
            kind: ApprovalKind::Orchestrator,
            tool: "claude-code".into(),
            working_folder: "a-folder".into(),
            session_label: "claude-code 7".into(),
            session_key: "claude-code:7:abcd".into(),
            process_pid: 7,
            process_fingerprint: "7:x".into(),
            secret_digest: "a".repeat(64),
            chain: vec!["7:x".into()],
            phrase: "amber-birch-cedar".into(),
            refused: refused.map(str::to_string),
            report: None,
        }
    }

    #[test]
    fn only_requests_that_wait_for_a_person_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore::open(&dir.path().join("shared"));
        let project = store.create_project("Demo", chrono::Utc::now()).unwrap().id;
        let now = chrono::Utc::now();
        // A request the board turned away is stored withdrawn: no notification.
        store
            .file_orchestrator_request(&project, approval(Some("board_session")), now)
            .unwrap();
        let mut asking = approval(None);
        asking.process_pid = 8;
        asking.session_key = "claude-code:8:abcd".into();
        asking.process_fingerprint = "8:x".into();
        store
            .file_orchestrator_request(&project, asking, now)
            .unwrap();
        assert_eq!(waiting(&store, &project, now), ["Q-2"]);
        // After its lifetime it is no longer notified.
        let later = now + chrono::Duration::seconds(601);
        assert!(waiting(&store, &project, later).is_empty());
    }

    #[test]
    fn the_message_is_in_the_boards_language_and_names_no_session() {
        let origin = PublicOrigin::parse("https://board.example.dev").unwrap();
        let ja = payload_of(PROJECT, "Q-3", Lang::Ja, &origin).unwrap();
        assert!(ja.urgent && ja.body.contains("承認"));
        assert_eq!(ja.tag, format!("approval:{PROJECT}:Q-3"));
        assert!(payload_of("not-an-id", "Q-3", Lang::En, &origin).is_none());
    }
}
