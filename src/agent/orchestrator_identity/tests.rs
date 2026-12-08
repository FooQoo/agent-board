use super::*;

fn process(pid: u32, command: &str, arguments: &str) -> Ancestor {
    Ancestor {
        pid,
        fingerprint: format!("{pid}:start {pid}"),
        command: command.into(),
        arguments: arguments.into(),
    }
}

#[test]
fn the_first_claude_or_codex_ancestor_is_the_chat() {
    let chain = [
        process(10, "zsh", "-zsh"),
        process(11, "/usr/local/bin/claude", "claude --resume"),
        process(12, "codex", "codex"),
        process(13, "zsh", "-zsh"),
    ];
    let found = identify(&chain, "/work", None).unwrap();
    assert_eq!((found.tool, found.pid), ("claude-code", 11));
    assert_eq!(found.chain, vec!["10:start 10", "11:start 11"]);
    assert_eq!(found.working_folder, "/work");
    assert!(found.session_key.starts_with("claude-code:11:"));
    assert!(found.session_label.starts_with("claude-code 11 "));
}

#[test]
fn a_windows_executable_names_the_chat_without_its_extension() {
    for (command, tool) in [
        ("claude.exe", "claude-code"),
        ("C:\\Users\\u\\.local\\bin\\CLAUDE.EXE", "claude-code"),
        ("codex.exe", "codex"),
    ] {
        let chain = [
            process(7, "cmd.exe", "cmd.exe"),
            process(8, command, command),
        ];
        let found = identify(&chain, "C:\\work", None).unwrap();
        assert_eq!((found.tool, found.pid), (tool, 8), "{command}");
    }
}

#[test]
fn a_script_run_by_an_interpreter_names_the_chat() {
    for (command, arguments, tool) in [
        ("node", "node /opt/lib/bin/codex --flag", "codex"),
        ("/bin/sh", "/bin/sh /tmp/x/claude", "claude-code"),
        (
            "2.1.3",
            "/home/u/.local/share/claude/versions/2.1.3 -p",
            "claude-code",
        ),
    ] {
        let chain = [process(5, command, arguments)];
        assert_eq!(
            identify(&chain, "/", None).unwrap().tool,
            tool,
            "{arguments}"
        );
    }
}

#[test]
fn a_shell_and_an_editor_are_no_chat() {
    let chain = [
        process(5, "zsh", "-zsh"),
        process(6, "node", "node server.js"),
        process(7, "/usr/bin/vim", "vim claude-notes.txt"),
    ];
    assert!(identify(&chain, "/", None).is_none());
}

#[test]
fn a_claude_session_id_gives_the_hook_key_and_never_appears_itself() {
    let chain = [process(11, "claude", "claude")];
    let found = identify(&chain, "/", Some("secret-session-id")).unwrap();
    assert_eq!(
        found.session_key,
        crate::agent::session_key::claude_key("secret-session-id")
    );
    assert!(!found.session_label.contains("secret-session-id"));
    // Codex has no such key.
    let chain = [process(12, "codex", "codex")];
    let found = identify(&chain, "/", Some("x")).unwrap();
    assert!(found.session_key.starts_with("codex:12:"));
}

#[test]
fn the_phrase_and_the_digest_are_stable_and_hide_the_secret() {
    let secret = new_secret().unwrap();
    assert!(secret.starts_with("orch_") && secret.len() > 40);
    assert_ne!(secret, new_secret().unwrap());
    let digest = digest_of_secret(&secret);
    assert_eq!(digest.len(), 64);
    assert!(!digest.contains(&secret));
    assert_eq!(phrase_of(&digest), phrase_of(&digest));
    assert_eq!(phrase_of(&digest).split('-').count(), 3);
}

#[test]
fn the_secret_is_kept_privately_and_found_again() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let chain = [process(std::process::id(), "claude", "claude")];
    let identity = identify(&chain, "/", None).unwrap();
    assert!(load_secret(dir.path(), &identity).is_none());
    let secret = load_or_create_secret(dir.path(), &identity).unwrap();
    assert_eq!(
        load_or_create_secret(dir.path(), &identity).unwrap(),
        secret
    );
    let file = dir
        .path()
        .join("orchestrator-secrets")
        .read_dir()
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    let folder = dir.path().join("orchestrator-secrets");
    assert_eq!(
        folder.metadata().unwrap().permissions().mode() & 0o777,
        0o700
    );
    // Another process (another fingerprint) has another secret.
    let other = identify(
        &[process(std::process::id(), "claude", "claude")],
        "/",
        None,
    )
    .map(|mut i| {
        i.fingerprint = "other".into();
        i
    });
    assert_ne!(
        load_or_create_secret(dir.path(), &other.unwrap()).unwrap(),
        secret
    );
    remove_secret(dir.path(), &identity);
    assert!(load_secret(dir.path(), &identity).is_none());
}

#[test]
fn a_long_or_disguised_folder_is_cut_and_stripped_before_it_is_asked() {
    let chain = [process(11, "claude", "claude")];
    let long = format!("/{}/tail-folder", "d".repeat(4000));
    let found = identify(&chain, &long, None).unwrap();
    let approval = approval_of(&found, "orch_x", None);
    assert!(approval.working_folder.starts_with('\u{2026}'));
    assert!(approval.working_folder.ends_with("/tail-folder"));
    assert_eq!(approval.working_folder.chars().count(), 200);
    let found = identify(&chain, "/a\u{202E}b\u{200B}c\nd", None).unwrap();
    assert_eq!(approval_of(&found, "orch_x", None).working_folder, "/abcd");
}

#[test]
fn an_empty_secret_file_is_replaced_and_no_temporary_file_stays() {
    let dir = tempfile::tempdir().unwrap();
    let chain = [process(std::process::id(), "claude", "claude")];
    let identity = identify(&chain, "/", None).unwrap();
    let folder = dir.path().join("orchestrator-secrets");
    std::fs::create_dir_all(&folder).unwrap();
    let hash = digest_hex(&identity.fingerprint);
    let path = folder.join(format!("{}-{}", identity.pid, &hash[..16]));
    std::fs::write(&path, "").unwrap();
    assert!(load_secret(dir.path(), &identity).is_none());
    let secret = load_or_create_secret(dir.path(), &identity).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), secret);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn no_ancestor_that_is_a_chat_is_no_session() {
    assert!(identify(&[], "/", None).is_none());
}
