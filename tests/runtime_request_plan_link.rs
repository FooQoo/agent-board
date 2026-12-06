//! A planning run started from a request that has no target card: it is linked to the request,
//! a request starts one run, and the run ends like any board run.

use board_core::system::{
    runs::BoardRunLink, store::NewWork, store::RuntimeError, store::RuntimeStore, store::WorkId,
    store::WorkKind,
};

fn work(root: &std::path::Path, store: &RuntimeStore, name: &str) -> WorkId {
    let ws = root.join(name);
    std::fs::create_dir(&ws).unwrap();
    store
        .create_work(NewWork {
            project_id: "demo",
            workspace: &ws,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: name,
            rank: 1,
        })
        .unwrap()
        .id
}

#[test]
fn a_request_starts_one_planning_run_and_the_run_knows_its_request() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    let first = work(root.path(), &store, "first");
    let second = work(root.path(), &store, "second");

    assert_eq!(store.request_plan_run("demo", "Q-1").unwrap(), None);
    store
        .link_request_run(first, "demo", "Q-1", "Plan it.", "{\"nextTaskId\":4}")
        .unwrap();
    assert_eq!(
        store.board_run_link_of(first).unwrap(),
        Some(BoardRunLink::Request {
            project_id: "demo".into(),
            request_id: "Q-1".into()
        })
    );
    assert_eq!(
        store.request_plan_brief(first).unwrap().as_deref(),
        Some("Plan it.")
    );
    // A planning run has no card: the card-based lookups do not see it.
    assert_eq!(store.board_run_of(first).unwrap(), None);

    let run = store.request_plan_run("demo", "Q-1").unwrap().unwrap();
    assert_eq!(run.work_id, first.0);
    assert_eq!(run.ended_at, None);
    assert_eq!(run.baseline, "{\"nextTaskId\":4}");

    // The same request cannot start a second run; another request can.
    assert!(matches!(
        store.link_request_run(second, "demo", "Q-1", "", ""),
        Err(RuntimeError::Conflict(_))
    ));
    store
        .link_request_run(second, "demo", "Q-2", "", "")
        .unwrap();

    store
        .record_board_run_end(first, 1_000_000, Some(0), &[])
        .unwrap();
    let run = store.request_plan_run("demo", "Q-1").unwrap().unwrap();
    assert_eq!(run.ended_at, Some(1_000_000));
    assert_eq!(run.exit_code, Some(0));
}

#[test]
fn a_card_run_is_still_found_by_its_card() {
    let root = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&root.path().join("agboard.db")).unwrap();
    let card = work(root.path(), &store, "card");
    store.link_board_run(card, "demo", 7).unwrap();
    assert_eq!(
        store.board_run_link_of(card).unwrap(),
        Some(BoardRunLink::Task {
            project_id: "demo".into(),
            task_id: 7
        })
    );
    assert_eq!(
        store.board_run_of(card).unwrap(),
        Some(("demo".to_owned(), 7))
    );
    assert_eq!(store.request_plan_run("demo", "Q-1").unwrap(), None);
    assert_eq!(store.request_plan_brief(card).unwrap(), None);
}
