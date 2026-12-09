//! The watcher's reconciliation registers a task the board never saved only once it loads.

use super::*;

#[test]
fn watcher_reconciliation_bootstraps_an_ordinary_task_once() {
    let f = Fixture::new();
    let id = f.task(
        "Ordinary task",
        Assignee::Human,
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nBody\n",
        false,
    );
    let markdown_path = f.path(id);
    let metadata_path = markdown_path.parent().unwrap().join("task.json");
    let markdown = std::fs::read(&markdown_path).unwrap();
    let strip = |path: &std::path::Path| {
        let mut metadata: crate::business::store::model::TaskMetadata =
            serde_json::from_slice(&task_record::read(path).unwrap()).unwrap();
        metadata.content_digest = None;
        metadata.acceptance_digest = None;
        let mut json = serde_json::to_vec_pretty(&metadata).unwrap();
        json.push(b'\n');
        task_record::write(path, json).unwrap();
    };
    strip(&metadata_path);
    // A task without digests and without a condition is one the board never registered: it is
    // not loaded, so it is left without a digest.
    let bare = f.task(
        "Bare task",
        Assignee::Human,
        "No acceptance conditions.",
        false,
    );
    let bare_path = f.path(bare).parent().unwrap().join("task.json");
    strip(&bare_path);

    assert!(f.store.auto_complete_all(at(2)).unwrap());
    let bare_saved: crate::business::store::model::TaskMetadata =
        serde_json::from_slice(&task_record::read(&bare_path).unwrap()).unwrap();
    assert_eq!(bare_saved.content_digest, None);
    assert!(!f.store.auto_complete_all(at(3)).unwrap());
    let saved: crate::business::store::model::TaskMetadata =
        serde_json::from_slice(&task_record::read(&metadata_path).unwrap()).unwrap();
    assert_eq!(
        saved.content_digest.as_deref(),
        Some(crate::business::store::ops::save::content_digest(&markdown).as_str())
    );
    assert_eq!(
        saved.acceptance_digest,
        crate::business::store::ops::save::acceptance_digest(&markdown)
    );
    assert_eq!(std::fs::read(&markdown_path).unwrap(), markdown);
}

#[test]
fn a_placed_task_is_registered_once_it_lists_a_valid_condition() {
    let f = Fixture::new();
    let source = f.task("Source", Assignee::Ai, OPEN, false);
    let json_path = f.path(source).parent().unwrap().join("task.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&task_record::read(json_path).unwrap()).unwrap();
    let map = json.as_object_mut().unwrap();
    map.remove("contentDigest");
    map.remove("acceptanceDigest");
    map.insert("id".into(), 70.into());
    let dir = f
        .path(source)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("70");
    std::fs::create_dir_all(&dir).unwrap();
    task_record::write(dir.join("task.json"), serde_json::to_vec(&json).unwrap()).unwrap();
    std::fs::write(dir.join("TASK.md"), "---\nacceptance: []\n---\n\nNone.\n").unwrap();

    f.store.auto_complete_all(at(2)).unwrap();
    let board = f.store.board(&f.project).unwrap();
    assert!(board.tasks.iter().all(|task| task.id != 70));
    assert!(board.problems.iter().any(|problem| {
        problem.file.ends_with("tasks/70/TASK.md")
            && problem.reason == crate::business::store::reader::UNREGISTERED_REASON
    }));

    // The TASK.md of a task the board wrote: valid conditions and a history.
    std::fs::copy(f.path(source), dir.join("TASK.md")).unwrap();
    f.store.auto_complete_all(at(3)).unwrap();
    let board = f.store.board(&f.project).unwrap();
    assert!(board.tasks.iter().any(|task| task.id == 70));
    let saved: crate::business::store::model::TaskMetadata =
        serde_json::from_slice(&task_record::read(dir.join("task.json")).unwrap()).unwrap();
    assert!(saved.content_digest.is_some(), "{:?}", board.problems);
}

use crate::business::store::records::test_fs as task_record;
