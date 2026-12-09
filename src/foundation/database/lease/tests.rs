use std::time::Duration;

use super::*;

fn database() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agboard.db");
    crate::foundation::database::open(&path).unwrap();
    (dir, path)
}

fn rows(path: &Path) -> i64 {
    rusqlite::Connection::open(path)
        .unwrap()
        .query_row("SELECT count(*) FROM app_write_leases", [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn a_held_lease_keeps_a_second_writer_out_until_it_is_dropped() {
    let (_dir, path) = database();
    let first = acquire(&path, "project/a", Duration::ZERO).unwrap();
    assert!(matches!(
        acquire(&path, "project/a", Duration::from_millis(50)),
        Err(LeaseError::Busy)
    ));
    // Another key is free.
    drop(acquire(&path, "project/b", Duration::ZERO).unwrap());
    drop(first);
    assert_eq!(rows(&path), 0);
    drop(acquire(&path, "project/a", Duration::ZERO).unwrap());
}

#[test]
fn a_waiting_writer_gets_the_lease_when_the_holder_lets_go() {
    let (_dir, path) = database();
    let first = acquire(&path, "k", Duration::ZERO).unwrap();
    let waiting = {
        let path = path.clone();
        std::thread::spawn(move || acquire(&path, "k", Duration::from_secs(5)).is_ok())
    };
    std::thread::sleep(Duration::from_millis(100));
    drop(first);
    assert!(waiting.join().unwrap());
}

#[test]
fn the_lease_of_a_process_that_is_gone_is_taken_over() {
    let (_dir, path) = database();
    let mut child = std::process::Command::new("true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO app_write_leases (key, owner, pid, fingerprint, acquired_at)
             VALUES ('k', 'gone', ?1, ?2, 0)",
            params![pid, format!("{pid}:unknown")],
        )
        .unwrap();
    drop(acquire(&path, "k", Duration::from_secs(1)).unwrap());
    assert_eq!(rows(&path), 0);
}

#[test]
fn a_lease_this_process_recorded_under_another_fingerprint_is_taken_over() {
    let (_dir, path) = database();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO app_write_leases (key, owner, pid, fingerprint, acquired_at)
             VALUES ('k', 'earlier', ?1, 'an earlier process', 0)",
            params![std::process::id()],
        )
        .unwrap();
    drop(acquire(&path, "k", Duration::from_secs(1)).unwrap());
}

#[test]
fn a_row_of_this_process_that_no_lease_holds_is_taken_over() {
    // A release that failed leaves the row; the process that left it must not stay locked out.
    let (_dir, path) = database();
    let (pid, fingerprint) = me();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO app_write_leases (key, owner, pid, fingerprint, acquired_at)
             VALUES ('k', 'lost', ?1, ?2, 0)",
            params![pid, fingerprint],
        )
        .unwrap();
    drop(acquire(&path, "k", Duration::from_secs(1)).unwrap());
    assert_eq!(rows(&path), 0);
}
