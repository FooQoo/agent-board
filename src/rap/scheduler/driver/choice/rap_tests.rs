//! Our own agents as the adapter (the default, or `RAP_DRIVER_<PROVIDER>=rap`), and the way back.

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
    assert!(env.contains(&("INITIAL_AGENT_MODE".into(), "workspace-write".into())));

    unsafe { std::env::set_var("RAP_DRIVER_CLAUDE", "rap") };
    let claude = pick(Provider::ClaudeCode);
    let command = claude
        .driver
        .command(&live_request(Provider::ClaudeCode), &LaunchMode::Live);
    assert_eq!(command.args, ["acp", "claude"]);
}

#[test]
fn rap_runs_one_shot_and_planning_launches_as_sessions_of_our_own_agent() {
    let exe = std::env::current_exe().unwrap();
    // SAFETY: nextest runs each test in its own process.
    unsafe {
        std::env::set_var("RAP_DRIVER_CODEX", "rap");
        std::env::set_var("RAP_DRIVER_CLAUDE", "rap");
        std::env::set_var("RAP_ACP_SELF", &exe);
    }
    let data_dir = std::path::Path::new("/data");
    for (provider, name) in [(Provider::Codex, "codex"), (Provider::ClaudeCode, "claude")] {
        let modes = [
            (
                SessionPhase::Execution,
                LaunchMode::OneShot { prompt: "go" },
            ),
            (SessionPhase::Planning, LaunchMode::OneShot { prompt: "go" }),
            (
                SessionPhase::Planning,
                LaunchMode::RequestPlan {
                    brief: "plan it",
                    data_dir,
                },
            ),
        ];
        for (phase, mode) in modes {
            let picked = select(provider, phase, &mode, None);
            assert!(picked.fallback.is_none() && picked.session, "{provider:?}");
            assert!(picked.driver.owns_stdout());
            let request = request(provider, phase, None);
            let command = picked.driver.command(&request, &mode);
            assert_eq!(command.program, exe.to_string_lossy());
            assert_eq!(command.args, ["acp", name], "{provider:?} {phase:?}");
        }
        // A planning run starts the agent in its planning mode, with `rap` allowed by the table.
        let planning = request(provider, SessionPhase::Planning, None);
        let env = rap_driver(provider).env(&planning);
        assert!(env.contains(&("INITIAL_AGENT_MODE".into(), "read-only".into())));
    }
    // The provider's own driver leaves those launches alone.
    unsafe { std::env::set_var("RAP_DRIVER_CODEX", "legacy") };
    let legacy = select(
        Provider::Codex,
        SessionPhase::Execution,
        &LaunchMode::OneShot { prompt: "go" },
        None,
    );
    assert!(!legacy.session && !legacy.driver.owns_stdout());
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
    // `legacy` is the way back.
    for value in [Some("legacy")] {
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

#[test]
fn an_unset_variable_runs_our_own_agent() {
    let exe = std::env::current_exe().unwrap();
    // SAFETY: nextest runs each test in its own process.
    unsafe { std::env::set_var("RAP_ACP_SELF", &exe) };
    for provider in [Provider::Codex, Provider::ClaudeCode] {
        let picked = pick(provider);
        assert!(picked.fallback.is_none() && picked.session, "{provider:?}");
        assert!(picked.driver.owns_stdout());
    }
}
