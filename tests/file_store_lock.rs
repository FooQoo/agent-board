//! Locks: the lifecycle lock refuses a second holder at once, and a project's write lease
//! makes a second writer wait instead of failing.

use std::sync::mpsc;
use std::time::Duration;

use board_core::business::store::{FileStore, layout, write_lease};
use board_core::error::CliError;
use board_core::foundation::lock::LifecycleLock;
use board_core::lifecycle::LifecycleGuard;

#[test]
fn lifecycle_lock_refuses_a_second_holder_until_the_first_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let first = LifecycleGuard::acquire(dir.path()).unwrap();

    let Err(err) = LifecycleLock::acquire(dir.path()) else {
        panic!("a second lifecycle lock must not be granted");
    };
    assert_eq!(err, CliError::DatabaseBusy);

    drop(first);
    LifecycleLock::acquire(dir.path()).unwrap();
}

#[test]
fn lifecycle_lock_is_a_plain_file() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = LifecycleGuard::acquire(dir.path()).unwrap();
    assert!(dir.path().join("lifecycle.lock").is_file());
}

#[test]
fn the_project_write_lease_waits_for_the_holder_instead_of_failing() {
    let dir = tempfile::tempdir().unwrap();
    let shared = dir.path().join("shared");
    let project = FileStore::open(&shared)
        .create_project("Alpha", chrono::Utc::now())
        .unwrap();
    let project_dir = layout::project_dir(&shared, &project.id);
    let held = write_lease::project(&project_dir).unwrap();

    let (tx, rx) = mpsc::channel();
    let path = project_dir.clone();
    let waiter = std::thread::spawn(move || {
        let _lease = write_lease::project(&path).unwrap();
        tx.send(()).unwrap();
    });

    assert!(
        rx.recv_timeout(Duration::from_millis(300)).is_err(),
        "the second writer must wait while the first holds the lock"
    );
    drop(held);
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the second writer proceeds after the release");
    waiter.join().unwrap();
}
