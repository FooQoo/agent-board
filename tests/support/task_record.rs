//! A task's state, formerly `tasks/<id>/task.json`, read and written straight in the data
//! area's database for tests that inspect or damage what a save stored. The functions take the
//! path the file had and mirror `std::fs`, so a test reads as it did with the file. Any other
//! path is passed on to `std::fs`.

#![allow(dead_code)]

use std::io;
use std::path::{Path, PathBuf};

fn is_record(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "task.json")
}

/// The data area (the folder holding `agboard.db` and `shared/`), the project ID, and the task
/// number of `<shared>/projects/<project>/tasks/<id>/task.json`.
fn locate(path: &Path) -> (PathBuf, String, i64) {
    let task_dir = path.parent().unwrap();
    let id: i64 = task_dir
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    let project_dir = task_dir.parent().unwrap().parent().unwrap();
    let project = project_dir
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let data = project_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    (data.to_path_buf(), project, id)
}

fn open(data: &Path) -> rusqlite::Connection {
    let db = rusqlite::Connection::open(data.join(board_core::brand::DB_FILE)).unwrap();
    db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
    db
}

/// The stored state of the task; `NotFound` when it has no record.
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    if !is_record(path.as_ref()) {
        return std::fs::read(path);
    }
    let (data, project, id) = locate(path.as_ref());
    open(&data)
        .query_row(
            "SELECT doc FROM board_tasks WHERE project_id = ?1 AND id = ?2",
            rusqlite::params![project, id],
            |r| r.get::<_, String>(0),
        )
        .map(String::into_bytes)
        .map_err(|_| io::Error::from(io::ErrorKind::NotFound))
}

/// [`read`] as text.
pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    read(path).map(|bytes| String::from_utf8(bytes).unwrap())
}

/// Replace the stored state of the task, and bump the project's revision as a board write does,
/// so a running watcher reloads it.
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    if !is_record(path.as_ref()) {
        return std::fs::write(path, contents);
    }
    let (data, project, id) = locate(path.as_ref());
    let text = String::from_utf8(contents.as_ref().to_vec()).unwrap();
    let db = open(&data);
    db.execute(
        "INSERT INTO board_tasks (project_id, id, doc) VALUES (?1, ?2, ?3)
         ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc",
        rusqlite::params![project, id, text],
    )
    .unwrap();
    bump(&db, &project);
    Ok(())
}

/// Delete the stored state of the task.
pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    if !is_record(path.as_ref()) {
        return std::fs::remove_file(path);
    }
    let (data, project, id) = locate(path.as_ref());
    let db = open(&data);
    db.execute(
        "DELETE FROM board_tasks WHERE project_id = ?1 AND id = ?2",
        rusqlite::params![project, id],
    )
    .unwrap();
    bump(&db, &project);
    Ok(())
}

fn bump(db: &rusqlite::Connection, project: &str) {
    db.execute(
        "INSERT INTO board_revisions (project_id, revision) VALUES (?1, 1)
         ON CONFLICT (project_id) DO UPDATE SET revision = revision + 1",
        [project],
    )
    .unwrap();
}
