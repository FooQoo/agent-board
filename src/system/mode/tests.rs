use super::*;
use crate::foundation::database::documents;

fn put(dir: &Path, text: &str) {
    documents::put_for_test(&documents::database_in(dir), "modes", text);
}

fn row(dir: &Path) -> Option<String> {
    documents::read(&documents::database_in(dir), "modes").unwrap()
}
use chrono::TimeZone;

#[test]
fn default_is_sparring_and_sleep_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc.with_ymd_and_hms(2026, 11, 24, 1, 2, 3).unwrap();
    assert_eq!(current(dir.path(), "p1"), ModeKind::Sparring);
    let saved = set(dir.path(), "p1", ModeKind::Sleep, now).unwrap();
    assert_eq!(saved.since, Some(now));
    assert_eq!(load(dir.path(), "p1").kind, ModeKind::Sleep);
    assert_eq!(current(dir.path(), "p2"), ModeKind::Sparring);
    set(dir.path(), "p1", ModeKind::Sparring, now).unwrap();
    assert_eq!(current(dir.path(), "p1"), ModeKind::Sparring);
}

#[test]
fn unknown_kind_and_broken_row_read_as_sparring() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), r#"{"projects":{"p1":{"kind":"party"}}}"#);
    assert_eq!(current(dir.path(), "p1"), ModeKind::Sparring);
    put(dir.path(), "not json");
    assert_eq!(current(dir.path(), "p1"), ModeKind::Sparring);
}

#[test]
fn set_keeps_an_unreadable_row_intact() {
    let dir = tempfile::tempdir().unwrap();
    for broken in ["not json", "[]", r#"{"projects":[]}"#] {
        put(dir.path(), broken);
        let now = Utc::now();
        assert!(set(dir.path(), "p1", ModeKind::Sleep, now).is_err());
        assert_eq!(row(dir.path()).as_deref(), Some(broken));
    }
}

#[test]
fn concurrent_saves_of_different_projects_both_survive() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    std::thread::scope(|scope| {
        for n in 0..8 {
            let path = dir.path();
            scope.spawn(move || {
                set(path, &format!("p{n}"), ModeKind::Sleep, now).unwrap();
            });
        }
    });
    for n in 0..8 {
        assert_eq!(current(dir.path(), &format!("p{n}")), ModeKind::Sleep);
    }
}
