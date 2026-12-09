use super::*;
use crate::foundation::database::documents;
use crate::foundation::lang::{Lang, saved_lang, saved_lang_in};

fn store(dir: &Path) -> PreferencesStore {
    PreferencesStore::new(dir)
}

fn put(dir: &Path, text: &str) {
    documents::put_for_test(&documents::database_in(dir), "preferences", text);
}

fn theme(mode: &str, accent: &str) -> Theme {
    Theme {
        mode: mode.to_string(),
        accent: accent.to_string(),
    }
}

#[test]
fn a_missing_row_reads_as_the_defaults() {
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(store(tmp.path()).load(), Preferences::default());
}

#[test]
fn a_saved_value_is_read_back_with_its_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let s = store(tmp.path());
    let saved = s
        .update(Patch {
            locale: Some("ja".to_string()),
            theme: Some(theme("dark", "teal")),
        })
        .unwrap();
    assert!(saved.revision >= unix_millis().saturating_sub(60_000));
    assert_eq!(s.load(), saved);
    assert!(
        documents::read(&documents::database_in(tmp.path()), "preferences")
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_partial_save_keeps_the_other_field() {
    let tmp = tempfile::tempdir().unwrap();
    let s = store(tmp.path());
    let first = s
        .update(Patch {
            locale: Some("ja".to_string()),
            theme: Some(theme("dark", "teal")),
        })
        .unwrap();
    assert!(first.revision > 0);
    let next = s
        .update(Patch {
            locale: None,
            theme: Some(theme("light", "red")),
        })
        .unwrap();
    assert_eq!(next.locale, "ja");
    assert_eq!(next.theme, theme("light", "red"));
    assert_eq!(next.revision, first.revision + 1);
}

#[test]
fn an_invalid_value_or_an_empty_patch_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let s = store(tmp.path());
    s.update(Patch {
        locale: Some("ja".to_string()),
        theme: None,
    })
    .unwrap();
    let before = s.load();
    for patch in [
        Patch {
            locale: Some("fr".to_string()),
            theme: None,
        },
        Patch {
            locale: None,
            theme: Some(theme("neon", "blue")),
        },
        Patch {
            locale: None,
            theme: Some(theme("light", "magenta")),
        },
        Patch {
            locale: None,
            theme: None,
        },
    ] {
        assert_eq!(s.update(patch), Err(UpdateError::Invalid));
    }
    assert_eq!(s.load(), before);
}

#[test]
fn a_broken_row_reads_as_the_defaults_and_the_next_save_replaces_it() {
    let tmp = tempfile::tempdir().unwrap();
    put(tmp.path(), "{ not json");
    let s = store(tmp.path());
    assert_eq!(s.load(), Preferences::default());
    let saved = s
        .update(Patch {
            locale: Some("ja".to_string()),
            theme: None,
        })
        .unwrap();
    assert_eq!(saved.theme, Preferences::default().theme);
    assert_eq!(s.load(), saved);
}

#[test]
fn a_save_after_an_invalid_row_gets_a_timestamp_revision_then_counts_up() {
    let tmp = tempfile::tempdir().unwrap();
    put(tmp.path(), "{ not json");
    let s = store(tmp.path());
    let patch = || Patch {
        locale: Some("ja".to_string()),
        theme: None,
    };
    let first = s.update(patch()).unwrap();
    assert!(first.revision > 1_000_000_000_000, "{}", first.revision);
    let second = s.update(patch()).unwrap();
    assert_eq!(second.revision, first.revision + 1);
}

#[test]
fn a_row_with_unknown_keys_or_another_version_is_not_used() {
    let tmp = tempfile::tempdir().unwrap();
    put(
        tmp.path(),
        r#"{"formatVersion":1,"revision":4,"locale":"ja","theme":{"mode":"dark","accent":"teal"},"extra":1}"#,
    );
    assert_eq!(store(tmp.path()).load(), Preferences::default());
    put(
        tmp.path(),
        r#"{"formatVersion":2,"revision":4,"locale":"ja","theme":{"mode":"dark","accent":"teal"}}"#,
    );
    assert_eq!(store(tmp.path()).load(), Preferences::default());
}

#[test]
fn a_save_that_cannot_be_written_reports_unavailable() {
    let tmp = tempfile::tempdir().unwrap();
    // A folder where the database file should be makes the write fail.
    std::fs::create_dir(tmp.path().join("agboard.db")).unwrap();
    let result = store(tmp.path()).update(Patch {
        locale: Some("ja".to_string()),
        theme: None,
    });
    assert_eq!(result, Err(UpdateError::Unavailable));
    assert_eq!(store(tmp.path()).load(), Preferences::default());
}

#[test]
fn the_board_writes_its_questions_in_the_saved_language() {
    let tmp = tempfile::tempdir().unwrap();
    let shared = tmp.path().join("shared");
    assert_eq!(saved_lang(&shared), Lang::En);
    assert_eq!(saved_lang_in(tmp.path()), Lang::En);
    let s = store(tmp.path());
    s.update(Patch {
        locale: Some("ja".to_string()),
        theme: None,
    })
    .unwrap();
    assert_eq!(saved_lang(&shared), Lang::Ja);
    assert_eq!(saved_lang_in(tmp.path()), Lang::Ja);
    s.update(Patch {
        locale: Some("en".to_string()),
        theme: None,
    })
    .unwrap();
    assert_eq!(saved_lang(&shared), Lang::En);
}
