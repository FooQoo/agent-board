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
    assert!(secret.starts_with("rapo_") && secret.len() > 40);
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
