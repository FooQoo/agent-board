//! The board's own history notes: they reach a card a person moved to Done, and a card that
//! takes no note is reported as skipped rather than failing.

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, Draft, NewTask};
use chrono::Utc;

fn ai_task(store: &FileStore, project: &board_core::domain::ProjectId) -> i64 {
    store
        .create_task(
            project,
            NewTask {
                title: "Work".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nEnglish body."
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            Utc::now(),
        )
        .unwrap()
        .id
}

fn human() -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    }
}

#[test]
fn a_board_note_reaches_an_ai_card_a_person_moved_to_done() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Notes", Utc::now()).unwrap().id;
    let id = ai_task(&store, &project);
    store
        .move_work_task_for_user(&project, id, Column::Done, human(), Utc::now())
        .unwrap();

    // The AI cannot write on its own Done card ...
    assert!(
        store
            .add_history(&project, id, Some("AI"), Utc::now())
            .is_err()
    );
    // ... but the board's note about the run is still kept.
    let noted = store
        .add_board_history(
            &project,
            id,
            "A person chose to stop here.",
            "人が止めると選びました。",
            Utc::now(),
        )
        .unwrap()
        .expect("the note is written");
    assert_eq!(
        noted.history.last().unwrap().reason,
        "A person chose to stop here."
    );
}

#[test]
fn a_card_that_takes_no_note_is_skipped_not_failed() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Notes", Utc::now()).unwrap().id;

    let archived = ai_task(&store, &project);
    store.archive_task(&project, archived, Utc::now()).unwrap();
    let draft = ai_task(&store, &project);
    store
        .set_draft(&project, draft, Some(Draft::Human), false, Utc::now())
        .unwrap();

    for id in [archived, draft, 999] {
        let outcome = store
            .add_board_history(&project, id, "Note.", "メモ。", Utc::now())
            .unwrap();
        assert!(outcome.is_none(), "task #{id} took a note");
    }
    let history = store.task(&project, archived).unwrap().history;
    assert_ne!(history.last().unwrap().reason, "Note.");
}
