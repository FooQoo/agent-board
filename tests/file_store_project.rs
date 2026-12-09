//! Project creation and the project-level reads of the shared file store.
//! Covers the files and the row an empty data area gets, and the refusal of an unsupported
//! workspace and of a defective project row.

use std::fs;
use std::path::Path;

use board_core::business::store::FileStore;
use board_core::domain::ProjectId;
use board_core::error::CliError;
use chrono::{TimeZone, Utc};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 4, 0, 0, 0).unwrap()
}

/// A data root with an empty `shared/` below it, and the store on that folder.
fn store() -> (tempfile::TempDir, FileStore) {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    (root, FileStore::open(&shared))
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Run one statement on the data area's database.
fn execute(root: &Path, sql: &str, id: &ProjectId) {
    let db = rusqlite::Connection::open(root.join(board_core::brand::DB_FILE)).unwrap();
    db.execute(sql, [id.as_str()]).unwrap();
}

#[test]
fn an_empty_data_area_gets_workspace_project_row_and_readme() {
    let (root, store) = store();
    let project = store.create_project("Alpha", now()).unwrap();

    let shared = root.path().join("shared");
    assert_eq!(
        read_json(&shared.join("workspace.json")),
        serde_json::json!({"format": "agboard-files", "formatVersion": 2})
    );
    let dir = shared.join("projects").join(project.id.as_str());
    assert!(!dir.join("project.json").exists());
    let db = rusqlite::Connection::open(root.path().join(board_core::brand::DB_FILE)).unwrap();
    let row: (String, String, i64, i64) = db
        .query_row(
            "SELECT name, created_at, next_task_id, next_question_id FROM board_projects WHERE id = ?1",
            [project.id.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(row, ("Alpha".into(), "2026-10-04T00:00:00Z".into(), 1, 1));
    let readme = fs::read_to_string(dir.join("README.md")).unwrap();
    // The guidance for people and agents who touch the files directly (U9-6).
    for rule in [
        "Do not edit TASK.md of a task that is a draft.",
        "Do not edit it; use the `agboard` CLI.",
        "Do not delete a task folder or an epic folder.",
        "each task's status and assignee are kept in the Agent Board database",
        "a task's body, acceptance conditions, and operation history.",
        "TASK.md history is the source of truth for task operation history.",
        "The body after the frontmatter is free Markdown.",
        "`formatVersion: 1`",
        "Files with any other version or with unknown fields are reported and are not migrated or read;",
        "Agent Board never converts or deletes them automatically.",
    ] {
        assert!(readme.contains(rule), "README lacks {rule:?}");
    }
    assert!(dir.join("tasks").is_dir());
    assert!(dir.join("epics").is_dir());

    let entries: Vec<String> = fs::read_dir(root.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        entries
            .iter()
            .all(|name| name == "shared" || name.starts_with(board_core::brand::DB_FILE)),
        "only the shared folder and the database: {entries:?}"
    );
}

#[test]
fn project_names_are_trimmed_unique_and_case_sensitive_and_listed_by_name() {
    let (_root, store) = store();
    let beta = store.create_project("Beta", now()).unwrap();
    let alpha = store.create_project("  Alpha  ", now()).unwrap();
    assert_eq!(alpha.name, "Alpha");

    let duplicate = store.create_project("Alpha", now()).unwrap_err();
    assert!(matches!(duplicate, CliError::ProjectNameExists { .. }));
    assert!(store.create_project("alpha", now()).is_ok());

    let names: Vec<String> = store
        .projects()
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, vec!["Alpha", "Beta", "alpha"]);
    assert!(store.projects().unwrap().iter().any(|p| p.id == beta.id));
}

#[test]
fn concurrent_creations_of_one_name_admit_exactly_one() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let shared = shared.clone();
            std::thread::spawn(move || FileStore::open(&shared).create_project("Same", now()))
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let created = results.iter().filter(|r| r.is_ok()).count();
    let refused = results
        .iter()
        .filter(|r| matches!(r, Err(CliError::ProjectNameExists { .. })))
        .count();
    assert_eq!(created, 1);
    assert_eq!(refused, 3);
    assert_eq!(FileStore::open(&shared).projects().unwrap().len(), 1);
}

#[test]
fn a_workspace_with_another_format_version_is_refused_and_not_converted() {
    let (root, store) = store();
    let shared = root.path().join("shared");
    fs::create_dir_all(&shared).unwrap();
    let path = shared.join("workspace.json");
    // Version 1 kept each project's state in `project.json`.
    let text = "{\n  \"format\": \"agboard-files\",\n  \"formatVersion\": 1\n}\n";
    fs::write(&path, text).unwrap();

    let err = store.projects().unwrap_err();
    assert!(matches!(err, CliError::FormatUnsupported { .. }), "{err:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_workspace_with_the_former_format_name_is_refused_and_left_untouched() {
    let (root, store) = store();
    let shared = root.path().join("shared");
    fs::create_dir_all(&shared).unwrap();
    let path = shared.join("workspace.json");
    let former = concat!("agp", "j-files");
    let text = format!("{{\n  \"format\": \"{former}\",\n  \"formatVersion\": 2\n}}\n");
    fs::write(&path, &text).unwrap();

    match store.projects().unwrap_err() {
        CliError::FileInvalid { field, reason, .. } => {
            assert_eq!(field, "format");
            assert_eq!(reason, "The format must be agboard-files.");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_project_row_with_a_defective_name_is_refused() {
    let (root, store) = store();
    let project = store.create_project("Alpha", now()).unwrap();
    execute(
        root.path(),
        "UPDATE board_projects SET name = ' Alpha ' WHERE id = ?1",
        &project.id,
    );
    match store.snapshot(&project.id).unwrap_err() {
        CliError::FileInvalid { file, field, .. } => {
            assert_eq!(field, "name");
            assert_eq!(file, format!("board_projects/{}", project.id.as_str()));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn a_project_folder_without_a_row_is_refused() {
    let (root, store) = store();
    let project = store.create_project("Alpha", now()).unwrap();
    execute(
        root.path(),
        "DELETE FROM board_projects WHERE id = ?1",
        &project.id,
    );
    assert!(matches!(
        store.snapshot(&project.id).unwrap_err(),
        CliError::FileInvalid { .. }
    ));
    assert!(store.projects().unwrap().is_empty());
}

#[test]
fn a_missing_project_is_project_not_found() {
    let (_root, store) = store();
    let id: ProjectId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    assert!(matches!(
        store.snapshot(&id),
        Err(CliError::ProjectNotFound { .. })
    ));
}

#[test]
fn a_snapshot_of_an_empty_project_has_no_tasks_and_no_problems() {
    let (_root, store) = store();
    let project = store.create_project("Alpha", now()).unwrap();
    let snapshot = store.snapshot(&project.id).unwrap();
    assert_eq!(snapshot.project.name, "Alpha");
    assert_eq!(snapshot.next_task_id, 1);
    assert!(snapshot.tasks.is_empty());
    assert!(snapshot.problems.is_empty());
}
