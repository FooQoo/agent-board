use super::*;

fn never(_: &Path) -> Result<(), String> {
    panic!("the probe must not run");
}

#[test]
fn the_setting_is_read_from_the_value_or_the_providers_default() {
    let of = Setting::parse;
    assert_eq!(of(None, Setting::Auto), Setting::Auto);
    assert_eq!(of(Some(""), Setting::Legacy), Setting::Legacy);
    assert_eq!(of(Some(" ACP "), Setting::Legacy), Setting::AcpExternal);
    assert_eq!(of(Some("auto"), Setting::Legacy), Setting::Auto);
    assert_eq!(
        of(Some("acp-external"), Setting::Legacy),
        Setting::AcpExternal
    );
    assert_eq!(of(Some(" RAP "), Setting::Legacy), Setting::Rap);
    assert_eq!(of(Some("legacy"), Setting::Auto), Setting::Legacy);
    for old in ["native", "default", "codex", "claude"] {
        assert_eq!(of(Some(old), Setting::Auto), Setting::Legacy, "{old}");
    }
}

#[test]
fn both_providers_default_to_our_own_acp_agent() {
    assert_eq!(CLAUDE_DEFAULT, Setting::Rap);
    assert_eq!(CODEX_DEFAULT, Setting::Rap);
}

#[test]
fn auto_uses_the_adapter_only_when_found_and_probed() {
    let path = Path::new("/adapters/claude-agent-acp");
    assert_eq!(
        decide(Setting::Auto, Some(path), false, |_| Ok(())),
        Decision::Acp
    );
    assert_eq!(
        decide(Setting::Auto, None, false, never),
        Decision::Fallback("the ACP adapter was not found".into())
    );
    assert_eq!(
        decide(
            Setting::Auto,
            Some(path),
            false,
            |_| Err("no answer".into())
        ),
        Decision::Fallback("no answer".into())
    );
}

#[test]
fn an_explicit_setting_never_falls_back_or_probes() {
    assert_eq!(
        decide(Setting::AcpExternal, None, true, never),
        Decision::Acp
    );
    assert_eq!(
        decide(Setting::Legacy, None, false, never),
        Decision::Native
    );
}

#[test]
fn auto_resumes_a_session_of_the_native_driver_on_it() {
    let path = Path::new("/adapters/claude-agent-acp");
    let Decision::Fallback(reason) = decide(Setting::Auto, Some(path), true, never) else {
        panic!("a native session must not go to the adapter");
    };
    assert!(reason.contains("saved session"));
}

#[test]
fn the_log_that_holds_the_session_id_says_which_driver_saved_it() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("attempt-1.jsonl"),
        "{\"type\":\"system\",\"session_id\":\"native-1\"}\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("attempt-2.jsonl"),
        format!(
            "{}\n{{\"id\":\"a\",\"result\":{{\"sessionId\":\"acp-1\"}}}}\n",
            crate::rap::runlog::ACP_LOG_MARKER
        ),
    )
    .unwrap();
    assert!(saved_by_native_driver(dir.path(), "native-1"));
    assert!(!saved_by_native_driver(dir.path(), "acp-1"));
    assert!(!saved_by_native_driver(dir.path(), "unknown"));
    assert!(!saved_by_native_driver(
        &dir.path().join("missing"),
        "native-1"
    ));
}

#[test]
fn only_live_execution_can_choose_the_external_adapter() {
    // SAFETY: nextest runs each test in its own process.
    unsafe { std::env::set_var("RAP_DRIVER_CLAUDE", "legacy") };
    for (phase, mode) in [
        (SessionPhase::Planning, LaunchMode::Live),
        (
            SessionPhase::Execution,
            LaunchMode::OneShot { prompt: "go" },
        ),
    ] {
        let picked = select(Provider::ClaudeCode, phase, &mode, None);
        assert!(picked.fallback.is_none());
        // The adapter drivers read the child's output themselves; the provider's own do not.
        assert!(!picked.driver.owns_stdout());
    }
}

#[test]
fn a_missing_adapter_falls_back_to_the_providers_own_driver_with_the_reason() {
    // SAFETY: nextest runs each test in its own process, and only this test reads these.
    unsafe {
        std::env::set_var("RAP_DRIVER_CLAUDE", "auto");
        std::env::set_var("RAP_ACP_CLAUDE_PATH", "/nonexistent/claude-agent-acp");
    }
    let picked = select(
        Provider::ClaudeCode,
        SessionPhase::Execution,
        &LaunchMode::Live,
        None,
    );
    let reason = picked.fallback.expect("the fallback is recorded");
    assert!(reason.contains("cannot be started"), "{reason}");
    assert!(!picked.driver.owns_stdout());
    // Forcing the adapter skips the probe and the fallback.
    unsafe { std::env::set_var("RAP_DRIVER_CLAUDE", "acp") };
    let forced = select(
        Provider::ClaudeCode,
        SessionPhase::Execution,
        &LaunchMode::Live,
        None,
    );
    assert!(forced.fallback.is_none());
    assert!(forced.driver.owns_stdout());
}
