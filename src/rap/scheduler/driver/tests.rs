use super::*;

#[test]
fn only_acp_selects_the_acp_driver() {
    assert_eq!(DriverChoice::parse(None), DriverChoice::Default);
    assert_eq!(DriverChoice::parse(Some("default")), DriverChoice::Default);
    assert_eq!(DriverChoice::parse(Some("")), DriverChoice::Default);
    assert_eq!(DriverChoice::parse(Some("acp")), DriverChoice::Acp);
    assert_eq!(DriverChoice::parse(Some(" ACP ")), DriverChoice::Acp);
}

#[test]
fn only_execution_sessions_with_a_hub_run_live() {
    assert!(runs_live(true, SessionPhase::Execution));
    assert!(!runs_live(false, SessionPhase::Execution));
    assert!(!runs_live(true, SessionPhase::Planning));
}
