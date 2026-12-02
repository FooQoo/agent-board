use super::store::{FILE_NAME, INTERNAL_DIR};
use super::*;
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
fn unknown_kind_and_broken_file_read_as_sparring() {
    let dir = tempfile::tempdir().unwrap();
    let internal = dir.path().join(INTERNAL_DIR);
    std::fs::create_dir_all(&internal).unwrap();
    std::fs::write(
        internal.join(FILE_NAME),
        r#"{"projects":{"p1":{"kind":"party"}}}"#,
    )
    .unwrap();
    assert_eq!(current(dir.path(), "p1"), ModeKind::Sparring);
    std::fs::write(internal.join(FILE_NAME), "not json").unwrap();
    assert_eq!(current(dir.path(), "p1"), ModeKind::Sparring);
}

#[test]
fn set_keeps_an_unreadable_file_intact() {
    let dir = tempfile::tempdir().unwrap();
    let internal = dir.path().join(INTERNAL_DIR);
    std::fs::create_dir_all(&internal).unwrap();
    let file = internal.join(FILE_NAME);
    for broken in ["not json", "[]", r#"{"projects":[]}"#] {
        std::fs::write(&file, broken).unwrap();
        let now = Utc::now();
        assert!(set(dir.path(), "p1", ModeKind::Sleep, now).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
    }
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert!(set(dir.path(), "p1", ModeKind::Sleep, Utc::now()).is_err());
    assert!(file.is_dir());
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

fn write_modes(dir: &std::path::Path, entry: &str) {
    let internal = dir.join(INTERNAL_DIR);
    std::fs::create_dir_all(&internal).unwrap();
    std::fs::write(
        internal.join(FILE_NAME),
        format!(r#"{{"projects":{{"p1":{entry}}}}}"#),
    )
    .unwrap();
}

#[test]
fn an_old_brainstorm_entry_reads_as_no_manual_mode() {
    let dir = tempfile::tempdir().unwrap();
    write_modes(
        dir.path(),
        r#"{"kind":"brainstorm","since":"2026-11-24T12:00:00Z","target":{"type":"epic","id":"E1"}}"#,
    );
    assert_eq!(current(dir.path(), "p1"), ModeKind::Sparring);
    assert_eq!(state(dir.path(), "p1").manual, None);
    let json = state(dir.path(), "p1").api_json(Local::now());
    assert_eq!(json["mode"], "sparring");
    assert!(json.get("manual").is_none());
    assert!(json.get("target").is_none());
}

#[test]
fn an_old_brainstorm_entry_leaves_the_schedule_in_charge() {
    let dir = tempfile::tempdir().unwrap();
    write_modes(
        dir.path(),
        r#"{"kind":"brainstorm","since":"2026-11-24T12:00:00Z","target":{"type":"task","id":"3"},"schedule":{"enabled":true,"start":"23:00","end":"08:00"}}"#,
    );
    let state = state(dir.path(), "p1");
    assert!(state.schedule.is_some());
    // The window is read in the machine's zone, so check both sides of it in local time.
    let local = |h, m| {
        Local
            .with_ymd_and_hms(2026, 11, 25, h, m, 0)
            .single()
            .unwrap()
    };
    assert_eq!(state.effective_at(local(23, 30)).kind, ModeKind::Sleep);
    assert_eq!(state.effective_at(local(12, 0)).kind, ModeKind::Sparring);
}

#[test]
fn saving_a_mode_over_an_old_brainstorm_entry_drops_the_target() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(INTERNAL_DIR).join(FILE_NAME);
    let old = r#"{"kind":"brainstorm","target":{"type":"epic","id":"E1"},"schedule":{"enabled":true,"start":"23:00","end":"08:00"}}"#;
    for apply in [
        |d: &std::path::Path| set(d, "p1", ModeKind::Sleep, Utc::now()).map(drop),
        |d: &std::path::Path| set(d, "p1", ModeKind::Sparring, Utc::now()).map(drop),
        |d: &std::path::Path| clear_manual(d, "p1"),
    ] {
        write_modes(dir.path(), old);
        apply(dir.path()).unwrap();
        let raw = std::fs::read_to_string(&file).unwrap();
        assert!(!raw.contains("target"), "{raw}");
        assert!(!raw.contains("brainstorm"), "{raw}");
        assert!(state(dir.path(), "p1").schedule.is_some(), "{raw}");
    }
}
