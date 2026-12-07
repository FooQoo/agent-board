//! A Done card refuses the AI's text edits, and still takes a person's.

use board_core::business::store::FileStore;
use board_core::business::tasks::{EditTarget, TaskEdit};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask};
use board_core::error::CliError;
use chrono::Utc;

#[test]
fn a_person_can_retitle_a_done_card_and_the_ai_cannot() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Edits", Utc::now()).unwrap().id;
    let id = store
        .create_task(
            &project,
            NewTask {
                title: "Work".into(),
                description: "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nEnglish body.".into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            Utc::now(),
        )
        .unwrap()
        .id;
    store
        .move_work_task_for_user(
            &project,
            id,
            Column::Done,
            ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            Utc::now(),
        )
        .unwrap();

    let by = |actor| TaskEdit {
        title: Some("Renamed"),
        actor,
        ..TaskEdit::default()
    };
    let refused = store.edit_task_with(&project, id, by(Actor::Ai), EditTarget::Card, Utc::now());
    assert!(
        matches!(refused, Err(CliError::TaskIsDone { .. })),
        "{refused:?}"
    );
    let edited = store
        .edit_task_with(&project, id, by(Actor::Human), EditTarget::Card, Utc::now())
        .unwrap();
    assert_eq!(edited.value.title, "Renamed");
}
