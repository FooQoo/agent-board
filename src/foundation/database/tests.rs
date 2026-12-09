use super::*;

fn journal_mode(connection: &Connection) -> String {
    connection
        .pragma_query_value(None, "journal_mode", |r| r.get(0))
        .unwrap()
}

#[test]
fn a_new_database_is_in_wal_mode_with_the_board_tables() {
    let root = tempfile::tempdir().unwrap();
    let db = root.path().join("agboard.db");
    open(&db).unwrap();
    let connection = connect(&db).unwrap();
    assert_eq!(journal_mode(&connection), "wal");
    let synchronous: i64 = connection
        .pragma_query_value(None, "synchronous", |r| r.get(0))
        .unwrap();
    assert_eq!(synchronous, 2, "FULL");
    let foreign_keys: i64 = connection
        .pragma_query_value(None, "foreign_keys", |r| r.get(0))
        .unwrap();
    assert_eq!(foreign_keys, 1);
    for table in ["board_revisions", "board_file_writes"] {
        let found: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name = ?1)",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert!(found, "{table}");
    }
}

#[cfg(unix)]
#[test]
fn the_database_and_its_wal_files_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let db = root.path().join("agboard.db");
    let held = open(&db).unwrap();
    held.execute("INSERT INTO board_revisions (project_id) VALUES ('p')", [])
        .unwrap();
    for name in ["agboard.db", "agboard.db-wal", "agboard.db-shm"] {
        let mode = std::fs::metadata(root.path().join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{name} is {mode:o}");
    }
}

#[test]
fn a_second_writer_gets_the_busy_error_after_the_timeout() {
    let root = tempfile::tempdir().unwrap();
    let db = root.path().join("agboard.db");
    open(&db).unwrap();
    let mut holder = connect(&db).unwrap();
    let _held = holder
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let mut waiter = connect_with_timeout(&db, Duration::from_millis(200)).unwrap();
    let started = std::time::Instant::now();
    let error = write_on(&mut waiter, |_| Ok::<_, DatabaseError>(())).unwrap_err();
    assert!(started.elapsed() >= Duration::from_millis(150));
    assert!(error.is_busy(), "{error}");
    assert!(matches!(error.into_cli(), CliError::DatabaseBusy));
}

#[test]
fn a_database_at_another_version_is_refused_and_a_foreign_file_is_not_switched_to_wal() {
    let root = tempfile::tempdir().unwrap();
    let db = root.path().join("agboard.db");
    open(&db).unwrap();
    let connection = connect(&db).unwrap();
    connection
        .pragma_update(None, "user_version", SCHEMA_VERSION - 1)
        .unwrap();
    assert!(matches!(
        open(&db),
        Err(DatabaseError::UnsupportedSchema(v)) if v == SCHEMA_VERSION - 1
    ));

    let other = root.path().join("other.db");
    Connection::open(&other)
        .unwrap()
        .execute("CREATE TABLE t (v INTEGER)", [])
        .unwrap();
    assert!(matches!(open(&other), Err(DatabaseError::Foreign)));
    assert_ne!(journal_mode(&Connection::open(&other).unwrap()), "wal");
}

#[test]
fn a_failed_write_rolls_back() {
    let root = tempfile::tempdir().unwrap();
    let db = root.path().join("agboard.db");
    open(&db).unwrap();
    let result: Result<(), DatabaseError> = write(&db, |tx| {
        tx.execute("INSERT INTO board_revisions (project_id) VALUES ('p')", [])?;
        Err(DatabaseError::Foreign)
    });
    assert!(result.is_err());
    let count: i64 = read(&db, |c| {
        Ok::<_, DatabaseError>(
            c.query_row("SELECT COUNT(*) FROM board_revisions", [], |r| r.get(0))?,
        )
    })
    .unwrap();
    assert_eq!(count, 0);
}
