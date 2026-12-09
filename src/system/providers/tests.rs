use std::path::{Path, PathBuf};

use super::*;

fn parse(text: &str) -> Loaded {
    parse_entries(text)
}

#[test]
fn a_valid_entry_is_read_with_its_defaults() {
    let loaded =
        parse(r#"[{"id":"example-agent","label":"Example","command":"example","args":["acp"]}]"#);
    assert!(loaded.notes.is_empty(), "{:?}", loaded.notes);
    let provider = &loaded.providers[0];
    assert_eq!(provider.id, "example-agent");
    assert_eq!(provider.tool(), "external:example-agent");
    assert_eq!(provider.resume, ResumeMode::Advertised);
    assert!(provider.planning);
    assert!(provider.env.is_empty());
}

#[test]
fn bad_files_and_bad_entries_are_skipped_not_raised() {
    assert!(parse("{ not json").providers.is_empty());
    assert!(!parse("{ not json").notes.is_empty());
    assert!(parse("").notes.is_empty());
    assert!(parse(r#"{"id":"x"}"#).providers.is_empty());
    let loaded = parse(
        r#"[
            {"id":"codex","command":"x"},
            {"id":"claude-code","command":"x"},
            {"id":"Bad Id","command":"x"},
            {"id":"no-command"},
            {"id":"bad-resume","command":"x","resume":"maybe"},
            {"id":"bad-args","command":"x","args":[1]},
            "text",
            {"id":"ok","command":"x","future":1},
            {"id":"ok","command":"y"}
        ]"#,
    );
    let ids: Vec<&str> = loaded.providers.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["ok"]);
    assert_eq!(loaded.providers[0].command, "x");
    let notes = loaded.notes.join("\n");
    assert!(notes.contains("reserved"), "{notes}");
    assert!(notes.contains("duplicate"), "{notes}");
    assert!(notes.contains("\"future\" is ignored"), "{notes}");
}

#[test]
fn a_missing_id_or_label_comes_from_the_command() {
    let loaded = parse(
        r#"[{"command":"/opt/bin/example-agent","args":["acp"]},
            {"command":"example-agent"},
            {"id":"example-agent-2","command":"z"},
            {"command":"codex"}]"#,
    );
    let ids: Vec<&str> = loaded.providers.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "example-agent",
            "example-agent-3",
            "example-agent-2",
            "codex-2"
        ]
    );
    assert_eq!(loaded.providers[0].label, "Example Agent");
}

#[test]
fn extra_arguments_expand_the_workspace_and_each_writable_root() {
    let mut provider = parse(r#"[{"id":"a","command":"x"}]"#).providers.remove(0);
    provider.cwd_arg = vec!["--add-dir".into(), "{writable_roots}".into()];
    let roots = [PathBuf::from("/r/one"), PathBuf::from("/r/two")];
    assert_eq!(
        provider.extra_args(Path::new("/w"), &roots),
        ["--add-dir", "/r/one", "--add-dir", "/r/two"]
    );
    assert!(provider.extra_args(Path::new("/w"), &[]).is_empty());
    provider.cwd_arg = vec!["--cwd={workspace}".into()];
    assert_eq!(provider.extra_args(Path::new("/w"), &roots), ["--cwd=/w"]);
}

#[test]
fn add_and_remove_keep_what_the_registry_already_holds() {
    let dir = tempfile::tempdir().unwrap();
    let path = path_in(dir.path());
    put(dir.path(), r#"[{"id":"keep","command":"k","future":true}]"#);
    let mut provider = parse(r#"[{"id":"new-one","label":"New","command":"n","args":["acp"]}]"#)
        .providers
        .remove(0);
    provider.planning = false;
    upsert(&path, &provider).unwrap();
    let text = stored(dir.path()).unwrap();
    assert!(text.contains("\"future\": true"), "{text}");
    let loaded = load_from(&path);
    assert_eq!(loaded.providers.len(), 2);
    assert!(!loaded.providers[1].planning);
    assert!(remove(&path, "new-one").unwrap());
    assert!(!remove(&path, "new-one").unwrap());
    assert_eq!(load_from(&path).providers.len(), 1);
}

#[test]
fn a_registry_that_is_not_an_array_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = path_in(dir.path());
    put(dir.path(), "{ broken");
    let provider = parse(r#"[{"id":"a","command":"x"}]"#).providers.remove(0);
    assert!(upsert(&path, &provider).is_err());
    assert_eq!(stored(dir.path()).as_deref(), Some("{ broken"));
}

#[test]
fn an_entry_the_reader_would_skip_is_not_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = path_in(dir.path());
    let mut provider = parse(r#"[{"id":"a","command":"x"}]"#).providers.remove(0);
    provider.id = "codex".into();
    assert!(upsert(&path, &provider).is_err());
    assert_eq!(stored(dir.path()), None);
}

#[test]
fn arguments_that_approve_everything_are_found_in_the_command_line() {
    let loaded = parse(
        r#"[{"id":"a","command":"x","args":["acp","--YOLO","--allow-all=true","--model","fast"],"cwdArg":["--auto-approve"]},
            {"id":"b","command":"x","args":["acp","--dangerously-skip-permissionsx"]}]"#,
    );
    assert_eq!(
        auto_approve_args(&loaded.providers[0]),
        ["--YOLO", "--allow-all=true", "--auto-approve"]
    );
    assert!(auto_approve_args(&loaded.providers[1]).is_empty());
    assert!(AUTO_APPROVE_PATTERNS.contains(&"--dangerously-skip-permissions"));
    let message = auto_approve_message("Example", &["--yolo".to_owned()]);
    assert!(message.contains("--yolo") && message.contains("Example"));
    let english = auto_approve_message_in(
        "Example",
        &["--yolo".to_owned()],
        crate::foundation::lang::Lang::En,
    );
    assert_eq!(english, message);
    let japanese = auto_approve_message_in(
        "Example",
        &["--yolo".to_owned()],
        crate::foundation::lang::Lang::Ja,
    );
    assert!(
        japanese.starts_with("Example は --yolo 付きで登録されており"),
        "{japanese}"
    );
}

fn put(data_dir: &Path, text: &str) {
    use crate::foundation::database::documents;
    documents::put_for_test(&documents::database_in(data_dir), ROW, text);
}

/// The registry's text as stored; `None` when nothing was saved.
fn stored(data_dir: &Path) -> Option<String> {
    registry_text(&path_in(data_dir)).unwrap()
}
