//! The run of a card is registered in one transaction: the work item, its provider, the
//! authorized first message, the saved session it resumes, and the link to the card. A failure in
//! a later step leaves no work item without its card.

use board_core::system::scheduler::Provider;
use board_core::system::{
    runs::CardRunRecord, store::NewWork, store::RuntimeStore, store::WorkKind,
};

fn record<'a>(
    workspace: &'a std::path::Path,
    resume: Option<(&'a str, &'a str)>,
) -> CardRunRecord<'a> {
    CardRunRecord {
        work: NewWork {
            project_id: "demo",
            workspace,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: "Work",
            rank: 1,
        },
        task_id: 7,
        provider: Provider::ClaudeCode,
        kept_agent: None,
        brief: b"Do the work.",
        authorized_by: "human",
        now: 1_700_000_000,
        resume,
        forced: false,
        replaces: None,
    }
}

#[test]
fn a_registered_run_is_linked_to_its_card_and_resumes_the_saved_session() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    let work = store
        .register_card_run(&record(root.path(), Some(("claude_code", "native-1"))))
        .unwrap();
    assert_eq!(
        store.board_run_of(work).unwrap(),
        Some(("demo".to_owned(), 7))
    );
    assert!(store.current_contract(work).unwrap().is_some());
    let sessions = store.sessions(work).unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].native_id.as_deref(), Some("native-1"));
}

#[test]
fn a_failed_registration_leaves_no_work_item_behind() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    // The saved session has no id, so the step after the work item and its contract fails.
    let failed = store.register_card_run(&record(root.path(), Some(("claude_code", " "))));
    assert!(failed.is_err());
    assert!(store.project_work("demo").unwrap().is_empty());
    assert_eq!(store.board_run_state("demo", 7).unwrap().state, "none");
}

#[test]
fn a_forced_run_marks_the_runs_that_continue_it() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    assert!(!store.card_run_forced("demo", 7, None).unwrap());
    store.register_card_run(&record(root.path(), None)).unwrap();
    assert!(!store.card_run_forced("demo", 7, None).unwrap());
    store
        .register_card_run(&CardRunRecord {
            forced: true,
            ..record(root.path(), None)
        })
        .unwrap();
    assert!(store.card_run_forced("demo", 7, None).unwrap());
    // A later run of the card, registered without the mark, continues the forced one.
    store.register_card_run(&record(root.path(), None)).unwrap();
    assert!(store.card_run_forced("demo", 7, None).unwrap());
    // Another card is not touched.
    assert!(!store.card_run_forced("demo", 8, None).unwrap());
}

#[test]
fn a_run_of_the_epic_after_the_forced_run_ends_the_exception() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    store
        .register_card_run(&CardRunRecord {
            forced: true,
            ..record(root.path(), None)
        })
        .unwrap();
    // Before the epic has a run, the forced run continues.
    assert!(store.card_run_forced("demo", 7, Some("SHIP")).unwrap());
    let key = store.epic_run_key("demo", "SHIP", 1_700_000_000).unwrap();
    // A key alone is not a run: the forced run still continues.
    assert!(store.card_run_forced("demo", 7, Some("SHIP")).unwrap());
    store
        .register_card_run(&CardRunRecord {
            task_id: key,
            ..record(root.path(), None)
        })
        .unwrap();
    // The epic's run took the card over; another epic's run would not.
    assert!(!store.card_run_forced("demo", 7, Some("SHIP")).unwrap());
    assert!(store.card_run_forced("demo", 7, Some("OTHER")).unwrap());
    assert!(store.card_run_forced("demo", 7, None).unwrap());
}

#[test]
fn a_run_that_takes_the_place_of_a_waiting_one_closes_it_in_the_same_transaction() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    let waiting = store.register_card_run(&record(root.path(), None)).unwrap();
    assert_eq!(store.board_run_state("demo", 7).unwrap().state, "queued");
    let work = store
        .register_card_run(&CardRunRecord {
            replaces: Some(waiting),
            ..record(root.path(), None)
        })
        .unwrap();
    let run = store.board_run_state("demo", 7).unwrap();
    assert_eq!((run.state, run.work_id), ("queued", Some(work.0)));
    let lanes: Vec<_> = store
        .project_work("demo")
        .unwrap()
        .into_iter()
        .map(|item| (item.id, item.lane))
        .collect();
    assert!(lanes.contains(&(waiting, board_core::system::store::BoardLane::Canceled)));
}

#[test]
fn a_failed_registration_leaves_the_run_it_was_to_replace_waiting() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    let waiting = store.register_card_run(&record(root.path(), None)).unwrap();
    // The saved session has no id, so the registration fails after the waiting run was closed.
    let failed = store.register_card_run(&CardRunRecord {
        replaces: Some(waiting),
        ..record(root.path(), Some(("claude_code", " ")))
    });
    assert!(failed.is_err());
    let run = store.board_run_state("demo", 7).unwrap();
    assert_eq!((run.state, run.work_id), ("queued", Some(waiting.0)));
    assert_eq!(store.project_work("demo").unwrap().len(), 1);
}
