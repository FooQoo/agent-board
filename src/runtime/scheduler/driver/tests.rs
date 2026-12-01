use super::*;
use crate::runtime::scheduler::ExternalId;

#[test]
fn only_execution_sessions_with_a_hub_run_live() {
    let codex = Provider::Codex;
    assert!(runs_live(true, SessionPhase::Execution, codex));
    assert!(!runs_live(false, SessionPhase::Execution, codex));
    assert!(!runs_live(true, SessionPhase::Planning, codex));
}

#[test]
fn an_external_provider_runs_live_in_every_phase() {
    let external = Provider::External(ExternalId::new("example-agent"));
    assert!(runs_live(true, SessionPhase::Planning, external));
    assert!(runs_live(true, SessionPhase::Execution, external));
    assert!(!runs_live(false, SessionPhase::Planning, external));
}
