//! A project's row in `board_projects`, read straight from the data area's database for tests
//! that check what a save stored.

#![allow(dead_code)]

use std::path::Path;

use serde_json::{Map, Value, json};

/// The row of the project whose folder is `project_dir`, in the camelCase shape the old
/// `project.json` had; `releaseVersion` is present only when it is set.
pub fn json(project_dir: &Path) -> Value {
    let id = project_dir.file_name().unwrap().to_str().unwrap();
    let data = project_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let db = rusqlite::Connection::open(data.join(board_core::brand::DB_FILE)).unwrap();
    db.query_row(
        "SELECT name, created_at, next_task_id, next_question_id, default_epics_seeded,
                release_version
         FROM board_projects WHERE id = ?1",
        [id],
        |r| {
            let mut row = Map::new();
            row.insert("id".into(), json!(id));
            row.insert("name".into(), json!(r.get::<_, String>(0)?));
            row.insert("createdAt".into(), json!(r.get::<_, String>(1)?));
            row.insert("nextTaskId".into(), json!(r.get::<_, i64>(2)?));
            row.insert("nextQuestionId".into(), json!(r.get::<_, i64>(3)?));
            row.insert("defaultEpicsSeeded".into(), json!(r.get::<_, bool>(4)?));
            if let Some(version) = r.get::<_, Option<String>>(5)? {
                row.insert("releaseVersion".into(), json!(version));
            }
            Ok(Value::Object(row))
        },
    )
    .unwrap()
}

/// [`json`] as text.
pub fn text(project_dir: &Path) -> String {
    serde_json::to_string_pretty(&json(project_dir)).unwrap()
}

/// Run one statement on the row of the project whose folder is `project_dir`; `?1` is its ID.
pub fn execute(project_dir: &Path, sql: &str) {
    let id = project_dir.file_name().unwrap().to_str().unwrap();
    let data = project_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let db = rusqlite::Connection::open(data.join(board_core::brand::DB_FILE)).unwrap();
    db.execute(sql, [id]).unwrap();
}
