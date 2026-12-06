//! A request that names a card is a note in that card's inbox: its state, delivery way, and
//! times are stored with the request, and a card that is Done takes none.

use board_core::business::decisions::SendRequestInput;
use board_core::business::decisions::record::{DeliveryWay, NoteState, RequestStatus, notes_of};
use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::error::CliError;
use chrono::Utc;

struct Fixture {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Notes", Utc::now()).unwrap().id;
    Fixture {
        _root: root,
        store,
        project,
    }
}

impl Fixture {
    fn card(&self, to: Column) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "Card".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id;
        if to != Column::Todo {
            self.store
                .move_work_task_for_user(
                    &self.project,
                    id,
                    to,
                    ChangeContext {
                        actor: Actor::Human,
                        reason: "move".into(),
                    },
                    Utc::now(),
                )
                .unwrap();
        }
        id
    }

    fn send(&self, text: &str, target: Option<i64>) -> Result<String, CliError> {
        self.store
            .send_request(
                &self.project,
                SendRequestInput {
                    text: text.into(),
                    images: Vec::new(),
                    target,
                    agent_id: None,
                },
                Utc::now(),
            )
            .map(|r| r.id)
    }

    fn requests(&self) -> Vec<board_core::business::decisions::record::RequestView> {
        self.store.snapshot(&self.project).unwrap().requests.clone()
    }
}

#[test]
fn a_target_request_is_pending_in_the_inbox_of_its_card() {
    let f = fixture();
    let card = f.card(Column::Doing);
    let note = f.send("Use the new endpoint.", Some(card)).unwrap();
    let plain = f.send("Unrelated.", None).unwrap();
    let other = f.card(Column::Doing);
    f.send("For another card.", Some(other)).unwrap();

    let requests = f.requests();
    let notes = notes_of(&requests, card);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].id, note);
    assert_eq!(notes[0].target_task_id, Some(card));
    let delivery = notes[0].delivery.as_ref().unwrap();
    assert_eq!(delivery.state, NoteState::Pending);
    assert!(delivery.way.is_none() && delivery.delivered_at.is_none());
    let plain = requests.iter().find(|r| r.id == plain).unwrap();
    assert!(plain.target_task_id.is_none() && plain.delivery.is_none());
}

#[test]
fn a_done_missing_or_invalid_target_is_refused() {
    let f = fixture();
    let done = f.card(Column::Done);
    assert!(matches!(
        f.send("Late.", Some(done)),
        Err(CliError::NoteTargetClosed { id }) if id == done
    ));
    assert!(matches!(
        f.send("Nowhere.", Some(999)),
        Err(CliError::TaskNotFound { id: 999 })
    ));
    assert!(matches!(
        f.send("Zero.", Some(0)),
        Err(CliError::InvalidValue { .. })
    ));
    assert!(f.requests().is_empty());
}

#[test]
fn delivery_is_recorded_once_with_its_way_and_time() {
    let f = fixture();
    let card = f.card(Column::Doing);
    let first = f.send("One.", Some(card)).unwrap();
    let second = f.send("Two.", Some(card)).unwrap();
    let delivered = f
        .store
        .mark_note_delivered(&f.project, &first, DeliveryWay::Hook, Utc::now())
        .unwrap();
    let d = delivered.delivery.unwrap();
    assert_eq!(d.state, NoteState::Delivered);
    assert_eq!(d.way, Some(DeliveryWay::Hook));
    let at = d.delivered_at.unwrap();

    // A second delivery keeps the first way and time.
    let again = f
        .store
        .mark_note_delivered(&f.project, &first, DeliveryWay::Live, Utc::now())
        .unwrap()
        .delivery
        .unwrap();
    assert_eq!(
        (again.way, again.delivered_at),
        (Some(DeliveryWay::Hook), Some(at))
    );

    // Every note stays; the other one is still pending. The state survives a reread.
    let notes = notes_of(&f.requests(), card);
    let states: Vec<_> = notes
        .iter()
        .map(|n| (n.id.clone(), n.delivery.as_ref().unwrap().state))
        .collect();
    assert_eq!(
        states,
        vec![(first, NoteState::Delivered), (second, NoteState::Pending)]
    );
}

#[test]
fn only_a_note_can_be_delivered_and_a_withdrawn_one_is_left_out() {
    let f = fixture();
    let card = f.card(Column::Doing);
    let plain = f.send("Plain.", None).unwrap();
    assert!(matches!(
        f.store
            .mark_note_delivered(&f.project, &plain, DeliveryWay::Live, Utc::now()),
        Err(CliError::InvalidValue { .. })
    ));
    let note = f.send("Note.", Some(card)).unwrap();
    f.store
        .withdraw_message(&f.project, &note, Actor::Human, Utc::now())
        .unwrap();
    assert!(matches!(
        f.store
            .mark_note_delivered(&f.project, &note, DeliveryWay::Live, Utc::now()),
        Err(CliError::RequestWithdrawn { .. })
    ));
    let requests = f.requests();
    assert!(notes_of(&requests, card).is_empty());
    assert_eq!(
        requests.iter().find(|r| r.id == note).unwrap().status,
        RequestStatus::Withdrawn
    );
}
