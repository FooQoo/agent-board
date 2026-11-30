//! `RAP_DRIVER_<PROVIDER>=rap`: our own agents as the adapter, and the way back.

use super::*;
use crate::rap::scheduler::LaunchRequest;
use crate::rap::scheduler::golden_tests::request;

fn live_request(provider: Provider) -> LaunchRequest {
    request(provider, SessionPhase::Execution, None)
}

fn pick(provider: Provider) -> Selected {
    select(provider, SessionPhase::Execution, &LaunchMode::Live, None)
}

#[test]
fn rap_runs_our_own_agent_as_the_boards_binary_started_again() {
    let exe = std::env::current_exe().unwrap();
    // SAFETY: nextest runs each test in its own process.
    unsafe {
        std::env::set_var("RAP_DRIVER_CODEX", "rap");
        std::env::set_var("RAP_ACP_SELF", &exe);
    }
    let picked = pick(Provider::Codex);
    assert!(picked.fallback.is_none());
    // The ACP client reads the child's output itself, as for any ACP adapter.
    assert!(picked.driver.owns_stdout());
    let request = live_request(Provider::Codex);
    let command = picked.driver.command(&request, &LaunchMode::Live);
    assert_eq!(command.program, exe.to_string_lossy());
    assert_eq!(command.args, ["acp", "codex"]);
    let env = picked.driver.env(&request);
    assert_eq!(
        env,
        [("INITIAL_AGENT_MODE".into(), "workspace-write".into())]
    );

    unsafe { std::env::set_var("RAP_DRIVER_CLAUDE", "rap") };
    let claude = pick(Provider::ClaudeCode);
    let command = claude
        .driver
        .command(&live_request(Provider::ClaudeCode), &LaunchMode::Live);
    assert_eq!(command.args, ["acp", "claude"]);
    // Only live execution is ours; the other launches keep the provider's own driver.
    let one_shot = select(
        Provider::Codex,
        SessionPhase::Execution,
        &LaunchMode::OneShot { prompt: "go" },
        None,
    );
    assert!(!one_shot.driver.owns_stdout());
}

#[test]
fn rap_falls_back_to_legacy_when_the_binary_is_missing_and_legacy_goes_back() {
    // SAFETY: as above.
    unsafe {
        std::env::set_var("RAP_DRIVER_CODEX", "rap");
        std::env::set_var("RAP_ACP_SELF", "/nonexistent/rap");
    }
    let picked = pick(Provider::Codex);
    let reason = picked.fallback.expect("the fallback is recorded");
    assert!(reason.contains("own binary"), "{reason}");
    assert!(!picked.driver.owns_stdout());
    // `legacy` is the way back, and an unset variable is the same.
    for value in [Some("legacy"), None] {
        unsafe {
            match value {
                Some(value) => std::env::set_var("RAP_DRIVER_CODEX", value),
                None => std::env::remove_var("RAP_DRIVER_CODEX"),
            }
        }
        let back = pick(Provider::Codex);
        assert!(back.fallback.is_none());
        assert!(!back.driver.owns_stdout());
    }
}
