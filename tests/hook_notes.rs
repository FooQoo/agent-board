//! A note sent to a running card that no live session took is handed over by the hook at the
//! next step (`way=hook`), once. Every test uses a temporary data area.

mod common;

use std::io::Cursor;

use board_core::agent::hook;
use board_core::business::decisions::SendRequestInput;
use board_core::business::decisions::record::{DeliveryWay, NoteState};
use board_core::business::store::FileStore;
use chrono::Utc;
use common::{connect_default_agent, demo_project, run_cli_with_connection};

struct Fx {
    root: tempfile::TempDir,
    store: FileStore,
    project: board_core::domain::ProjectId,
}

fn fx(running: bool) -> (Fx, String) {
    let root = tempfile::tempdir().unwrap();
    demo_project(root.path());
    let secret = connect_default_agent(root.path(), "Demo");
    if running {
        let (code, _, err) = run_cli_with_connection(
            root.path(),
            &secret,
            &[
                "--project",
                "Demo",
                "state",
                "1",
                "running",
                "--actor",
                "ai",
                "--reason",
                "Working.",
            ],
        );
        assert_eq!(code, 0, "{err}");
    }
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    (
        Fx {
            root,
            store,
            project,
        },
        secret,
    )
}

impl Fx {
    fn note(&self, text: &str) -> String {
        self.store
            .send_request(
                &self.project,
                SendRequestInput {
                    text: text.into(),
                    images: vec![],
                    target: Some(1),
                    agent_id: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id
    }

    fn event(&self, event: &str) -> Option<String> {
        let input = serde_json::json!({"hook_event_name": event, "session_id": "s1"});
        hook::run(
            "claude",
            &mut Cursor::new(input.to_string().into_bytes()),
            &self.root.path().join("shared"),
            Some("Demo"),
        )
    }

    fn delivery(&self, id: &str) -> (NoteState, Option<DeliveryWay>) {
        let d = self
            .store
            .request(&self.project, id)
            .unwrap()
            .delivery
            .unwrap();
        (d.state, d.way)
    }
}

fn notes_of(output: &Option<String>) -> String {
    let text = output.as_deref().unwrap_or_default();
    text.split("AGBOARD_NOTES\\n")
        .nth(1)
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_hook_hands_over_each_note_of_a_running_card_once() {
    let (fx, secret) = fx(true);
    unsafe { std::env::set_var("AGBOARD_CONNECTION_SECRET", &secret) };
    assert!(fx.event("SessionStart").is_some());
    let first = fx.note("Use the new API.");
    let second = fx.note("Keep it small.");

    let output = fx.event("PostToolUse");
    let notes = notes_of(&output);
    assert!(notes.contains("Use the new API."), "{output:?}");
    assert!(notes.contains("Keep it small."), "{output:?}");
    assert!(notes.contains("agboard message ack"), "{output:?}");
    assert!(
        notes.find("Q-1").unwrap_or(usize::MAX) < notes.find("Q-2").unwrap_or(0),
        "oldest first"
    );
    assert_eq!(
        fx.delivery(&first),
        (NoteState::Delivered, Some(DeliveryWay::Hook))
    );
    assert_eq!(
        fx.delivery(&second),
        (NoteState::Delivered, Some(DeliveryWay::Hook))
    );

    // Shown once: the next step carries no notes (and nothing else changed for the table).
    assert!(notes_of(&fx.event("PostToolUse")).is_empty());
    assert!(notes_of(&fx.event("PostToolUse")).is_empty());
}

#[test]
fn a_note_delivered_another_way_or_for_a_card_that_is_not_running_is_not_shown() {
    let (fx, secret) = fx(true);
    unsafe { std::env::set_var("AGBOARD_CONNECTION_SECRET", &secret) };
    let early = fx.note("Already in the first instruction.");
    fx.store
        .mark_note_delivered(&fx.project, &early, DeliveryWay::Brief, Utc::now())
        .unwrap();
    assert!(notes_of(&fx.event("PostToolUse")).is_empty());
    assert_eq!(
        fx.delivery(&early),
        (NoteState::Delivered, Some(DeliveryWay::Brief))
    );

    // The card goes back to waiting: its note stays pending for the first instruction.
    let (code, _, err) = run_cli_with_connection(
        fx.root.path(),
        &secret,
        &[
            "--project",
            "Demo",
            "state",
            "1",
            "paused",
            "--actor",
            "ai",
            "--reason",
            "Waiting.",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let waiting = fx.note("For later.");
    assert!(notes_of(&fx.event("PostToolUse")).is_empty());
    assert_eq!(fx.delivery(&waiting), (NoteState::Pending, None));
}

#[test]
fn a_session_with_no_connection_is_handed_no_note() {
    let (fx, _secret) = fx(true);
    unsafe { std::env::remove_var("AGBOARD_CONNECTION_SECRET") };
    let note = fx.note("Nobody knows who reads this.");
    assert!(notes_of(&fx.event("PostToolUse")).is_empty());
    assert_eq!(fx.delivery(&note), (NoteState::Pending, None));
}
