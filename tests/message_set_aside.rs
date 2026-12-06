//! Setting a finished question aside from the lists, and the pages of the finished ones: the
//! message file stays, an open question is refused, and the newest finished ones come first.

use std::path::PathBuf;

use board_core::business::decisions::message::MessageKind;
use board_core::business::decisions::record::{AnswerVia, QuestionKind};
use board_core::business::decisions::{AnswerItem, AskInput, AskQuestion, SendRequestInput};
use board_core::business::store::FileStore;
use board_core::business::store::model::Choice;
use board_core::business::store::notify::SettledPlace;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::error::CliError;
use chrono::Utc;

struct Fixture {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
    task: i64,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let shared: PathBuf = root.path().join("shared");
    let store = FileStore::open(&shared);
    let project = store.create_project("Aside", Utc::now()).unwrap().id;
    let task = store
        .create_task(
            &project,
            NewTask {
                title: "Work".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            Utc::now(),
        )
        .unwrap()
        .id;
    let ctx = ChangeContext {
        actor: Actor::Ai,
        reason: "Start".into(),
    };
    store
        .move_work_task(&project, task, Column::Doing, ctx, Utc::now())
        .unwrap();
    Fixture {
        _root: root,
        store,
        project,
        task,
    }
}

impl Fixture {
    fn ask(&self, body: &str) -> String {
        self.store
            .ask_questions(
                &self.project,
                AskInput {
                    held: false,
                    urgent: None,
                    kind: QuestionKind::Decision,
                    actor: Actor::Ai,
                    questions: vec![AskQuestion {
                        body: body.into(),
                        choices: vec![
                            Choice {
                                id: "a".into(),
                                label: "A".into(),
                            },
                            Choice {
                                id: "b".into(),
                                label: "B".into(),
                            },
                        ],
                        recommended_choice_id: None,
                        tasks: Vec::new(),
                        images: Vec::new(),
                    }],
                    tasks: vec![self.task],
                },
                Utc::now(),
            )
            .unwrap()
            .remove(0)
            .id
    }

    fn answer(&self, id: &str) {
        self.store
            .answer_questions(
                &self.project,
                vec![AnswerItem {
                    question_id: id.into(),
                    choice_id: Some("a".into()),
                    text: None,
                    images: Vec::new(),
                }],
                AnswerVia::Ui,
                Utc::now(),
            )
            .unwrap();
    }
}

#[test]
fn finished_messages_come_newest_first_in_pages_without_the_open_ones() {
    let f = fixture();
    let ids: Vec<String> = (1..=4).map(|n| f.ask(&format!("Question {n}"))).collect();
    for id in &ids[..3] {
        f.answer(id);
    }
    // An answer no agent took in yet is the agent's turn, so it is not over and is not paged.
    let (none, next) = f.store.settled_messages(&f.project, None, 2, None).unwrap();
    assert!(none.is_empty() && next.is_none());
    f.store
        .accept_answers(&f.project, &ids[..3], Utc::now())
        .unwrap();
    // The fourth stays open: it is never in the finished pages.
    let (first, next) = f.store.settled_messages(&f.project, None, 2, None).unwrap();
    let listed: Vec<&str> = first.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, [ids[2].as_str(), ids[1].as_str()]);
    let next: SettledPlace = next.expect("a cursor after the first page");
    assert_eq!(next.id, ids[1]);
    let (second, last) = f
        .store
        .settled_messages(&f.project, None, 2, Some(&next))
        .unwrap();
    let listed: Vec<&str> = second.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, [ids[0].as_str()]);
    assert!(last.is_none());

    // The cursor is a keyset: a message set aside from the first page between two reads makes the
    // second page neither skip nor repeat a row.
    f.store.set_aside_message(&f.project, &ids[2]).unwrap();
    let (again, last) = f
        .store
        .settled_messages(&f.project, None, 2, Some(&next))
        .unwrap();
    let listed: Vec<&str> = again.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, [ids[0].as_str()]);
    assert!(last.is_none());

    // A message set aside leaves the pages and does not count in them.
    let (page, next) = f.store.settled_messages(&f.project, None, 2, None).unwrap();
    let listed: Vec<&str> = page.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, [ids[1].as_str(), ids[0].as_str()]);
    assert!(next.is_none());
}

#[test]
fn an_open_question_cannot_be_set_aside_and_an_answered_one_can_without_touching_its_file() {
    let f = fixture();
    let open = f.ask("Still waiting");
    let answered = f.ask("Answered");
    f.answer(&answered);

    let refused = f.store.set_aside_message(&f.project, &open).unwrap_err();
    assert!(matches!(refused, CliError::MessageStillOpen { .. }));

    let before = f.store.message(&f.project, &answered).unwrap();
    f.store.set_aside_message(&f.project, &answered).unwrap();
    // Doing it again changes nothing.
    f.store.set_aside_message(&f.project, &answered).unwrap();
    assert_eq!(
        f.store.set_aside_ids(&f.project).unwrap(),
        std::slice::from_ref(&answered)
    );
    // The record is as it was: the same state, still readable, still answered.
    let after = f.store.message(&f.project, &answered).unwrap();
    assert_eq!(
        serde_json::to_value(&before).unwrap(),
        serde_json::to_value(&after).unwrap()
    );
    assert_eq!(after.state(), "closed");
}

#[test]
fn a_request_is_set_aside_once_it_is_no_longer_open_and_then_never_paged() {
    let f = fixture();
    let send = |text: &str| {
        f.store
            .send_request(
                &f.project,
                SendRequestInput {
                    text: text.into(),
                    ..SendRequestInput::default()
                },
                Utc::now(),
            )
            .unwrap()
            .id
    };
    let open = send("Still open");
    let withdrawn = send("Withdrawn");
    let accepted = send("Accepted");
    let planning = send("Planning");
    // An open request is withdrawn by the server first; the store alone refuses it.
    let refused = f.store.set_aside_message(&f.project, &open).unwrap_err();
    assert!(matches!(refused, CliError::MessageStillOpen { .. }));
    f.store
        .withdraw_message(&f.project, &withdrawn, Actor::Human, Utc::now())
        .unwrap();
    f.store
        .accept_message(&f.project, &accepted, Actor::Ai, Utc::now())
        .unwrap();
    // A plan that is going on: the server stops it before it sets the request aside.
    f.store
        .accept_request_for_plan(&f.project, &planning, Actor::Ai, Utc::now())
        .unwrap();
    for id in [&withdrawn, &accepted, &planning] {
        f.store.set_aside_message(&f.project, id).unwrap();
    }
    let (page, next) = f
        .store
        .settled_messages(&f.project, Some(MessageKind::Request), 10, None)
        .unwrap();
    assert!(page.is_empty() && next.is_none(), "{page:?}");
}

#[test]
fn an_unknown_message_is_not_found() {
    let f = fixture();
    let error = f.store.set_aside_message(&f.project, "Q-99").unwrap_err();
    assert!(matches!(error, CliError::MessageNotFound { .. }));
}
