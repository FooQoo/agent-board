use super::*;

fn store(dir: &Path) -> NotificationSettingsStore {
    NotificationSettingsStore::new(dir)
}

fn put(dir: &Path, text: &str) {
    documents::put_for_test(&documents::database_in(dir), ROW, text);
}

fn patch(json: serde_json::Value) -> Patch {
    serde_json::from_value(json).unwrap()
}

#[test]
fn a_missing_row_reads_as_the_defaults() {
    let tmp = tempfile::tempdir().unwrap();
    let loaded = store(tmp.path()).load();
    assert_eq!(loaded, NotificationSettings::default());
    assert!(loaded.kinds.results);
    assert!(!loaded.kinds.questions && !loaded.kinds.history);
}

#[test]
fn a_saved_value_is_read_back_and_all_off_is_allowed() {
    let tmp = tempfile::tempdir().unwrap();
    let s = store(tmp.path());
    let saved = s
        .update(patch(serde_json::json!({
            "kinds": {"results": false, "questions": false, "history": false}
        })))
        .unwrap();
    assert_eq!(s.load(), saved);
    assert!(!saved.kinds.results && !saved.kinds.questions);
    assert!(
        documents::read(&documents::database_in(tmp.path()), ROW)
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_partial_save_keeps_the_other_groups_and_counts_revisions() {
    let tmp = tempfile::tempdir().unwrap();
    let s = store(tmp.path());
    let first = s
        .update(patch(serde_json::json!({
            "kinds": {"results": true, "questions": true, "history": false}
        })))
        .unwrap();
    let next = s
        .update(patch(serde_json::json!({
            "kinds": {"results": true, "questions": false, "history": true}
        })))
        .unwrap();
    assert!(!next.kinds.questions && next.kinds.history);
    assert_eq!(next.revision, first.revision + 1);
}

#[test]
fn invalid_patches_save_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let s = store(tmp.path());
    assert_eq!(
        s.update(patch(serde_json::json!({}))),
        Err(UpdateError::Invalid)
    );
    assert!(
        serde_json::from_value::<Patch>(serde_json::json!({"kinds": {"results": true}})).is_err()
    );
    assert!(serde_json::from_value::<Patch>(serde_json::json!({"extra": 1})).is_err());
    assert_eq!(s.load(), NotificationSettings::default());
    assert_eq!(
        documents::read(&documents::database_in(tmp.path()), ROW).unwrap(),
        None
    );
}

#[test]
fn an_invalid_row_reads_as_the_defaults() {
    let tmp = tempfile::tempdir().unwrap();
    put(tmp.path(), "{not json");
    assert_eq!(store(tmp.path()).load(), NotificationSettings::default());
    put(
        tmp.path(),
        r#"{"formatVersion":2,"revision":3,"kinds":{"results":false,"questions":false,"stateChanges":false,"history":false},"stateChanges":{"started":true,"pending":true,"done":true}}"#,
    );
    assert_eq!(store(tmp.path()).load(), NotificationSettings::default());
}

#[test]
fn the_removed_state_change_groups_are_refused_in_a_patch_and_in_the_row() {
    assert!(
        serde_json::from_value::<Patch>(serde_json::json!({
            "stateChanges": {"started": true, "pending": true, "done": true}
        }))
        .is_err()
    );
    assert!(
        serde_json::from_value::<Patch>(serde_json::json!({
            "kinds": {"results": true, "questions": false, "stateChanges": true, "history": false}
        }))
        .is_err()
    );
    let tmp = tempfile::tempdir().unwrap();
    put(
        tmp.path(),
        r#"{"formatVersion":1,"revision":7,"kinds":{"results":false,"questions":true,"history":false},"periodic":{"enabled":true,"intervalMinutes":240}}"#,
    );
    assert_eq!(store(tmp.path()).load(), NotificationSettings::default());
}
