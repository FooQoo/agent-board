use super::*;
use crate::foundation::database;
use rusqlite::TransactionBehavior;

struct Fixture {
    _root: tempfile::TempDir,
    shared: PathBuf,
    connection: Connection,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    fs::create_dir_all(&shared).unwrap();
    let connection = database::open(&root.path().join("agboard.db")).unwrap();
    Fixture {
        _root: root,
        shared,
        connection,
    }
}

impl Fixture {
    fn record(&mut self, path: &str, old: Option<&str>, change: Change<'_>) -> Intent {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let intent = record_intent(&tx, "p1", path, old, change).unwrap();
        tx.commit().unwrap();
        intent
    }

    fn recover(&mut self) -> Result<usize, CliError> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let result = recover_intents(&tx, &self.shared, "p1");
        if result.is_ok() {
            tx.commit().unwrap();
        }
        result
    }

    fn rows(&self) -> i64 {
        self.connection
            .query_row("SELECT COUNT(*) FROM board_file_writes", [], |r| r.get(0))
            .unwrap()
    }

    fn file(&self, path: &str) -> PathBuf {
        self.shared.join(path)
    }
}

const PATH: &str = "projects/p1/tasks/1/TASK.md";

#[test]
fn apply_replaces_the_file_creating_folders_and_removes_the_row() {
    let mut f = fixture();
    let intent = f.record(PATH, None, Change::Write(b"new"));
    assert_eq!(
        pending_bytes(&f.connection, PATH).unwrap(),
        Some(Some(b"new".to_vec()))
    );
    apply_intent(&f.connection, &f.shared, &intent).unwrap();
    assert_eq!(fs::read(f.file(PATH)).unwrap(), b"new");
    assert_eq!(f.rows(), 0);
    assert_eq!(pending_bytes(&f.connection, PATH).unwrap(), None);
    let leftovers: Vec<_> = fs::read_dir(f.file(PATH).parent().unwrap())
        .unwrap()
        .collect();
    assert_eq!(leftovers.len(), 1);
}

#[test]
fn recovery_when_the_file_was_already_replaced_only_removes_the_row() {
    let mut f = fixture();
    f.record(PATH, Some(&content_digest(b"old")), Change::Write(b"new"));
    fs::create_dir_all(f.file(PATH).parent().unwrap()).unwrap();
    fs::write(f.file(PATH), b"new").unwrap();
    assert_eq!(f.recover().unwrap(), 1);
    assert_eq!(fs::read(f.file(PATH)).unwrap(), b"new");
    assert_eq!(f.rows(), 0);
}

#[test]
fn recovery_when_the_file_is_not_replaced_yet_rolls_forward() {
    let mut f = fixture();
    f.record(PATH, Some(&content_digest(b"old")), Change::Write(b"new"));
    fs::create_dir_all(f.file(PATH).parent().unwrap()).unwrap();
    fs::write(f.file(PATH), b"old").unwrap();
    assert_eq!(f.recover().unwrap(), 1);
    assert_eq!(fs::read(f.file(PATH)).unwrap(), b"new");
    assert_eq!(f.rows(), 0);

    // A new file: the old digest is NULL and the file is missing.
    f.record(
        "projects/p1/epics/E-1/EPIC.md",
        None,
        Change::Write(b"epic"),
    );
    assert_eq!(f.recover().unwrap(), 1);
    assert_eq!(
        fs::read(f.file("projects/p1/epics/E-1/EPIC.md")).unwrap(),
        b"epic"
    );
}

#[test]
fn recovery_refuses_a_file_someone_else_changed_and_keeps_the_row() {
    let mut f = fixture();
    f.record(PATH, Some(&content_digest(b"old")), Change::Write(b"new"));
    fs::create_dir_all(f.file(PATH).parent().unwrap()).unwrap();
    fs::write(f.file(PATH), b"edited by hand").unwrap();
    let error = f.recover().unwrap_err();
    assert_eq!(error.code(), "file_error");
    assert!(matches!(&error, CliError::FileError { file, .. } if file == PATH));
    assert_eq!(fs::read(f.file(PATH)).unwrap(), b"edited by hand");
    assert_eq!(f.rows(), 1);
    assert!(pending_bytes(&f.connection, PATH).unwrap().is_some());
}

#[test]
fn a_delete_intent_is_applied_or_found_done() {
    let mut f = fixture();
    fs::create_dir_all(f.file(PATH).parent().unwrap()).unwrap();
    fs::write(f.file(PATH), b"old").unwrap();
    let intent = f.record(PATH, Some(&content_digest(b"old")), Change::Delete);
    assert_eq!(pending_bytes(&f.connection, PATH).unwrap(), Some(None));
    apply_intent(&f.connection, &f.shared, &intent).unwrap();
    assert!(!f.file(PATH).exists());
    assert_eq!(f.rows(), 0);

    // Recovery: not deleted yet, then already deleted.
    fs::write(f.file(PATH), b"old").unwrap();
    f.record(PATH, Some(&content_digest(b"old")), Change::Delete);
    assert_eq!(f.recover().unwrap(), 1);
    assert!(!f.file(PATH).exists());
    f.record(PATH, Some(&content_digest(b"old")), Change::Delete);
    assert_eq!(f.recover().unwrap(), 1);
    assert_eq!(f.rows(), 0);
}

#[test]
fn paths_outside_the_shared_folder_are_rejected() {
    let mut f = fixture();
    let tx = f
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    for bad in [
        "../x/TASK.md",
        "projects/../../x",
        "/etc/passwd",
        "projects//x",
        "./x",
        "",
        "C:/x",
        "a\\b",
    ] {
        let error = record_intent(&tx, "p1", bad, None, Change::Write(b"x")).unwrap_err();
        assert_eq!(error.code(), "file_error", "{bad}");
    }
    record_intent(&tx, "p1", "projects/p1/a.md", None, Change::Write(b"x")).unwrap();
    // A second pending write to the same path is refused.
    assert!(record_intent(&tx, "p1", "projects/p1/a.md", None, Change::Delete).is_err());
}

#[test]
fn the_revision_counts_up_per_project() {
    let mut f = fixture();
    let tx = f
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    assert_eq!(bump_revision(&tx, "p1").unwrap(), 1);
    assert_eq!(bump_revision(&tx, "p1").unwrap(), 2);
    assert_eq!(bump_revision(&tx, "p2").unwrap(), 1);
}
