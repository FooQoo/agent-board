use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::*;
use crate::rap::scheduler::acp::transport::LOG_MARKER;
use crate::rap::scheduler::driver::DriverChoice;
use crate::rap::scheduler::output::session_id_in;
use crate::rap::scheduler::{AttemptId, Claim, SessionId, WorkId};

fn request(provider: Provider, phase: SessionPhase) -> LaunchRequest {
    LaunchRequest {
        claim: Claim {
            work_id: WorkId(1),
            session_id: SessionId(1),
            attempt_id: AttemptId(1),
            epoch: 1,
            phase,
            provider,
            workspace: PathBuf::from("/ws"),
            contract_id: None,
            native_id: None,
        },
        contract_document: None,
        is_direct_execution: false,
        connection_secret: None,
    }
}

#[test]
fn the_session_id_is_read_from_the_reply_to_new_or_from_an_update() {
    let new = r#"{"jsonrpc":"2.0","id":"a","result":{"sessionId":"s-1"}}"#;
    assert_eq!(CODEX.session_id(new).as_deref(), Some("s-1"));
    let update =
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s-2","update":{}}}"#;
    assert_eq!(CODEX.session_id(update).as_deref(), Some("s-2"));
    // Our own requests name the session too, but they are not where it is learned.
    let prompt =
        r#"{"jsonrpc":"2.0","id":"b","method":"session/prompt","params":{"sessionId":"s-3"}}"#;
    assert_eq!(CODEX.session_id(prompt), None);
    assert_eq!(
        CODEX.session_id(r#"{"jsonrpc":"2.0","id":"c","result":{}}"#),
        None
    );
    assert_eq!(CODEX.session_id("not json"), None);
}

#[test]
fn a_saved_log_is_read_by_the_driver_that_wrote_it() {
    let dir = tempfile::tempdir().unwrap();
    let acp = dir.path().join("acp.jsonl");
    std::fs::write(
        &acp,
        format!(
            "{}\n{}\n",
            LOG_MARKER, r#"{"jsonrpc":"2.0","id":"a","result":{"sessionId":"acp-9"}}"#
        ),
    )
    .unwrap();
    assert_eq!(
        session_id_in(&acp, Provider::Codex).as_deref(),
        Some("acp-9")
    );
    // A log without the marker is the provider's own: the same reply is no session id there.
    let native = dir.path().join("native.jsonl");
    std::fs::write(
        &native,
        "{\"type\":\"thread.started\",\"thread_id\":\"t-1\"}\n{\"jsonrpc\":\"2.0\",\"id\":\"a\",\"result\":{\"sessionId\":\"acp-9\"}}\n",
    )
    .unwrap();
    assert_eq!(
        session_id_in(&native, Provider::Codex).as_deref(),
        Some("t-1")
    );
}

#[test]
fn the_launch_is_the_adapter_with_the_mode_of_its_phase() {
    let exec = request(Provider::Codex, SessionPhase::Execution);
    let command = CODEX.command(&exec, &LaunchMode::Live);
    assert!(command.program.ends_with("codex-acp") || std::env::var("RAP_ACP_CODEX_PATH").is_ok());
    assert!(command.args.is_empty());
    assert_eq!(
        CODEX.env(&exec),
        [(
            "INITIAL_AGENT_MODE".to_owned(),
            "workspace-write".to_owned()
        )]
    );
    let plan = request(Provider::Codex, SessionPhase::Planning);
    assert_eq!(CODEX.env(&plan)[0].1, "read-only");
    assert_eq!(CLAUDE.mode(SessionPhase::Execution), Some("acceptEdits"));
    assert_eq!(CLAUDE.mode(SessionPhase::Planning), Some("plan"));
    assert!(
        CLAUDE
            .env(&request(Provider::ClaudeCode, SessionPhase::Execution))
            .is_empty()
    );
}

#[test]
fn only_live_execution_runs_choose_the_acp_driver() {
    use crate::rap::scheduler::driver::pick;
    let program = |choice, phase, mode: &LaunchMode<'_>| {
        let driver = pick(choice, Provider::Codex, phase, mode);
        driver
            .command(&request(Provider::Codex, phase), mode)
            .program
    };
    let live = LaunchMode::Live;
    let one_shot = LaunchMode::OneShot { prompt: "go" };
    assert_eq!(
        program(DriverChoice::Default, SessionPhase::Execution, &live),
        "codex"
    );
    assert_eq!(
        program(DriverChoice::Acp, SessionPhase::Execution, &one_shot),
        "codex"
    );
    assert_eq!(
        program(DriverChoice::Acp, SessionPhase::Planning, &live),
        "codex"
    );
    assert_ne!(
        program(DriverChoice::Acp, SessionPhase::Execution, &live),
        "codex"
    );
}

#[test]
fn a_session_that_ran_no_turn_did_not_finish() {
    let observed = Observed::default();
    assert!(!CODEX.exited_clean(true, true, &observed));
    observed.turns_ended.fetch_add(1, Ordering::SeqCst);
    assert!(CODEX.exited_clean(true, true, &observed));
    assert!(!CODEX.exited_clean(true, false, &observed));
    observed.idle_ended.store(true, Ordering::SeqCst);
    assert!(CODEX.exited_clean(true, false, &observed));
}
