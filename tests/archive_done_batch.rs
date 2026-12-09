//! Archiving Done cards together archives all of them or none.

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask};
use chrono::Utc;

#[test]
fn a_failed_save_of_one_card_archives_none_of_them() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Archive", Utc::now()).unwrap().id;
    let mut ids = Vec::new();
    for title in ["First", "Second"] {
        let id = store
            .create_task(
                &project,
                NewTask {
                    title: title.into(),
                    description: "Body.".into(),
                    assignee: Assignee::Human,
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
        ids.push(id);
    }
    // A write to the second card's TASK.md is pending and its file was edited since, so the
    // save stops before anything is committed.
    let db = rusqlite::Connection::open(root.path().join(board_core::brand::DB_FILE)).unwrap();
    db.execute(
        "INSERT INTO board_file_writes (project_id, path, old_digest, new_digest, new_bytes, created_at)
         VALUES (?1, ?2, 'old', 'new', x'00', '2026-01-01T00:00:00Z')",
        [
            project.as_str(),
            &format!("projects/{}/tasks/{}/TASK.md", project.as_str(), ids[1]),
        ],
    )
    .unwrap();

    let result = store.archive_done(&project, &ids, Utc::now());
    db.execute("DELETE FROM board_file_writes", []).unwrap();

    assert!(result.is_err(), "the save was expected to fail");
    for id in &ids {
        let task = store.task(&project, *id).unwrap();
        assert!(task.archived_at.is_none(), "task #{id} was archived alone");
    }
}
