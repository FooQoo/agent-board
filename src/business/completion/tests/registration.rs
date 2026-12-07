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
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        metadata.content_digest = None;
        metadata.acceptance_digest = None;
        let mut json = serde_json::to_vec_pretty(&metadata).unwrap();
        json.push(b'\n');
        std::fs::write(path, json).unwrap();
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
        serde_json::from_slice(&std::fs::read(&bare_path).unwrap()).unwrap();
    assert_eq!(bare_saved.content_digest, None);
    assert!(!f.store.auto_complete_all(at(3)).unwrap());
    let saved: crate::business::store::model::TaskMetadata =
        serde_json::from_slice(&std::fs::read(&metadata_path).unwrap()).unwrap();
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
