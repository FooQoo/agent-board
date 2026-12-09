use super::*;
use crate::business::store::layout;
use crate::business::store::records::task_doc;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

struct Fixture {
    _root: tempfile::TempDir,
    shared: PathBuf,
    project: PathBuf,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let project = shared.join("projects").join(PROJECT);
    fs::create_dir_all(project.join("tasks/1")).unwrap();
    database::open(&layout::database_file(&shared)).unwrap();
    Fixture {
        _root: root,
        shared,
        project,
    }
}

fn change(target: &str, old: Option<&str>, new: Option<&str>) -> FileChange {
    FileChange {
        target: PathBuf::from(target),
        old: old.map(|s| s.as_bytes().to_vec()),
        new: new.map(|s| s.as_bytes().to_vec()),
    }
}

fn pending(f: &Fixture) -> i64 {
    records::connection(&f.shared)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM board_file_writes", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_record_and_a_file_are_saved_together() {
    let f = fixture();
    save_batch_locked(
        &f.project,
        vec![
            change("tasks/1/task.json", None, Some("{}")),
            change("tasks/1/TASK.md", None, Some("body")),
        ],
    )
    .unwrap();
    assert_eq!(
        task_doc(&f.project, 1).unwrap().as_deref(),
        Some(&b"{}"[..])
    );
    assert_eq!(
        fs::read_to_string(f.project.join("tasks/1/TASK.md")).unwrap(),
        "body"
    );
    assert!(!f.project.join("tasks/1/task.json").exists());
    assert_eq!(pending(&f), 0);
    assert!(!f.project.join(".internal").exists(), "no journal folder");
}

#[test]
fn a_stale_old_value_saves_nothing() {
    let f = fixture();
    fs::write(f.project.join("tasks/1/TASK.md"), "edited").unwrap();
    let err = save_batch_locked(
        &f.project,
        vec![
            change("tasks/1/task.json", None, Some("{}")),
            change("tasks/1/TASK.md", Some("before"), Some("after")),
        ],
    )
    .unwrap_err();
    assert!(matches!(err, CliError::FileError { .. }), "{err:?}");
    assert_eq!(
        task_doc(&f.project, 1).unwrap(),
        None,
        "the record rolled back"
    );
    assert_eq!(
        fs::read_to_string(f.project.join("tasks/1/TASK.md")).unwrap(),
        "edited"
    );

    let err = save_batch_locked(
        &f.project,
        vec![change("tasks/1/task.json", Some("{}"), Some("{\"a\":1}"))],
    )
    .unwrap_err();
    assert!(matches!(err, CliError::FileError { .. }), "{err:?}");
}

#[test]
fn a_crash_after_the_commit_is_rolled_forward_and_a_direct_edit_is_kept() {
    let f = fixture();
    fs::write(f.project.join("tasks/1/TASK.md"), "old").unwrap();
    // A committed intent whose file was not replaced yet, as a crash leaves it.
    database::write(&layout::database_file(&f.shared), |tx| {
        record_intent(
            tx,
            PROJECT,
            &format!("projects/{PROJECT}/tasks/1/TASK.md"),
            Some(&content_digest(b"old")),
            Change::Write(b"new"),
        )
    })
    .unwrap();
    assert_eq!(recover_locked(&f.project).unwrap(), 1);
    assert_eq!(
        fs::read_to_string(f.project.join("tasks/1/TASK.md")).unwrap(),
        "new"
    );
    assert_eq!(pending(&f), 0);

    database::write(&layout::database_file(&f.shared), |tx| {
        record_intent(
            tx,
            PROJECT,
            &format!("projects/{PROJECT}/tasks/1/TASK.md"),
            Some(&content_digest(b"new")),
            Change::Write(b"newer"),
        )
    })
    .unwrap();
    fs::write(f.project.join("tasks/1/TASK.md"), "by hand").unwrap();
    assert!(recover_locked(&f.project).is_err());
    assert!(
        save_batch_locked(
            &f.project,
            vec![change("tasks/1/task.json", None, Some("{}"))]
        )
        .is_err(),
        "nothing is saved while a write is unresolved"
    );
    assert_eq!(
        fs::read_to_string(f.project.join("tasks/1/TASK.md")).unwrap(),
        "by hand"
    );
}

#[test]
fn a_deleted_message_takes_its_empty_folder_and_bad_targets_are_refused() {
    let f = fixture();
    save_batch_locked(&f.project, vec![change("qa/Q-1/QA.md", None, Some("q"))]).unwrap();
    assert!(
        !f.project.join("qa/Q-1/QA.md").exists(),
        "a message is a record"
    );
    fs::create_dir_all(f.project.join("qa/Q-1")).unwrap();
    save_batch_locked(&f.project, vec![change("qa/Q-1/QA.md", Some("q"), None)]).unwrap();
    assert!(!f.project.join("qa/Q-1").exists());

    for target in ["tasks/1/notes.md", "../x/QA.md", "project.json"] {
        assert!(
            save_batch_locked(&f.project, vec![change(target, None, Some("x"))]).is_err(),
            "{target}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_symlinked_task_folder_is_refused() {
    let f = fixture();
    let outside = f._root.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, f.project.join("tasks/2")).unwrap();
    assert!(
        save_batch_locked(&f.project, vec![change("tasks/2/TASK.md", None, Some("x"))]).is_err()
    );
    assert!(!outside.join("TASK.md").exists());
}
