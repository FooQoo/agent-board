//! Setting a finished question aside from the lists, and the pages of the finished ones: the
//! message file stays, an open question is refused, and the newest finished ones come first.

use std::path::PathBuf;

use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::error::CliError;
use board_core::file_store::model::Choice;
use board_core::file_store::qa::{AnswerVia, QuestionKind};
use board_core::file_store::{AnswerItem, AskInput, AskQuestion, FileStore};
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
                    brainstorm: None,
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
    let (none, more) = f.store.settled_messages(&f.project, None, 2, 0).unwrap();
    assert!(none.is_empty() && !more);
    f.store
        .accept_answers(&f.project, &ids[..3], Utc::now())
        .unwrap();
    // The fourth stays open: it is never in the finished pages.
    let (first, more) = f.store.settled_messages(&f.project, None, 2, 0).unwrap();
    let listed: Vec<&str> = first.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, [ids[2].as_str(), ids[1].as_str()]);
    assert!(more);
    let (second, more) = f.store.settled_messages(&f.project, None, 2, 2).unwrap();
    let listed: Vec<&str> = second.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, [ids[0].as_str()]);
    assert!(!more);

    // A message set aside leaves the pages and does not count in them.
    f.store.set_aside_message(&f.project, &ids[2]).unwrap();
    let (page, more) = f.store.settled_messages(&f.project, None, 2, 0).unwrap();
    let listed: Vec<&str> = page.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, [ids[1].as_str(), ids[0].as_str()]);
    assert!(!more);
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
fn an_unknown_message_is_not_found() {
    let f = fixture();
    let error = f.store.set_aside_message(&f.project, "Q-99").unwrap_err();
    assert!(matches!(error, CliError::MessageNotFound { .. }));
}
