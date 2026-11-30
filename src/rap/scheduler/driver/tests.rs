use super::*;

#[test]
fn only_execution_sessions_with_a_hub_run_live() {
    assert!(runs_live(true, SessionPhase::Execution));
    assert!(!runs_live(false, SessionPhase::Execution));
    assert!(!runs_live(true, SessionPhase::Planning));
}
