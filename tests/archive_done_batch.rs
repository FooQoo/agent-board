//! Archiving Done cards together archives all of them or none.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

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
    // The second card's folder takes no new file, so its save fails.
    let project_dir = root.path().join("shared/projects").join(project.as_str());
    let second = project_dir.join("tasks").join(ids[1].to_string());
    assert!(second.is_dir(), "{}", second.display());
    std::fs::set_permissions(&second, std::fs::Permissions::from_mode(0o555)).unwrap();

    let result = store.archive_done(&project, &ids, Utc::now());
    std::fs::set_permissions(&second, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(result.is_err(), "the save was expected to fail");
    for id in &ids {
        let task = store.task(&project, *id).unwrap();
        assert!(task.archived_at.is_none(), "task #{id} was archived alone");
    }
}
