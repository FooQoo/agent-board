use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::*;
use crate::rap::scheduler::acp::transport::LOG_MARKER;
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
fn a_forced_adapter_serves_live_execution_only() {
    use crate::rap::scheduler::driver::select;
    // SAFETY: the variable is read only by this process's selection, in this test.
    unsafe { std::env::set_var("RAP_DRIVER_CODEX", "acp") };
    let program = |phase, mode: &LaunchMode<'_>| {
        select(Provider::Codex, phase, mode, None)
            .driver
            .command(&request(Provider::Codex, phase), mode)
            .program
    };
    let live = LaunchMode::Live;
    let one_shot = LaunchMode::OneShot { prompt: "go" };
    assert_eq!(program(SessionPhase::Execution, &one_shot), "codex");
    assert_eq!(program(SessionPhase::Planning, &live), "codex");
    assert_ne!(program(SessionPhase::Execution, &live), "codex");
}

#[test]
fn a_codex_run_in_a_linked_worktree_may_write_its_git_folders() {
    use std::process::Command;
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let work = dir.path().join("work");
    let git = |args: &[&str], cwd: &std::path::Path| {
        let ok = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(cwd)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    };
    std::fs::create_dir(&repo).unwrap();
    git(&["init", "-q"], &repo);
    git(&["commit", "-q", "--allow-empty", "-m", "first"], &repo);
    git(&["worktree", "add", "-q", work.to_str().unwrap()], &repo);

    let mut exec = request(Provider::Codex, SessionPhase::Execution);
    exec.claim.workspace = work.clone();
    let env = CODEX.env(&exec);
    let (name, value) = env.iter().find(|(n, _)| n == "CODEX_CONFIG").unwrap();
    assert_eq!(name, "CODEX_CONFIG");
    let config: serde_json::Value = serde_json::from_str(value).unwrap();
    let roots = config["sandbox_workspace_write"]["writable_roots"]
        .as_array()
        .unwrap();
    let texts: Vec<&str> = roots.iter().filter_map(|r| r.as_str()).collect();
    assert!(texts.iter().any(|r| r.ends_with("objects")), "{texts:?}");
    assert!(texts.iter().any(|r| r.contains("worktrees")), "{texts:?}");

    // A normal checkout keeps its git folder inside the workspace: nothing to add.
    exec.claim.workspace = repo;
    assert!(CODEX.env(&exec).iter().all(|(n, _)| n != "CODEX_CONFIG"));
    // Planning runs read-only and takes no config.
    let mut plan = request(Provider::Codex, SessionPhase::Planning);
    plan.claim.workspace = work;
    assert!(CODEX.env(&plan).iter().all(|(n, _)| n != "CODEX_CONFIG"));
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

/// The `-c` settings in the flags our own Codex agent is given.
fn codex_flags_of(request: &LaunchRequest) -> Vec<String> {
    let env = OWN_CODEX.env(request);
    let (_, value) = env
        .iter()
        .find(|(name, _)| name == crate::rap::acp_agent::CODEX_FLAGS)
        .expect("the flags of the board");
    let flags: Vec<String> = serde_json::from_str(value).unwrap();
    flags.chunks(2).map(|pair| pair[1].clone()).collect()
}

#[test]
fn our_codex_agent_gets_the_network_and_the_subagent_setting_the_hand_written_driver_gave() {
    use crate::rap::scheduler::SUBAGENTS_MARKER;
    use crate::rap::scheduler::claude_policy::tests::set_user_policy;
    set_user_policy(None);
    let network = "sandbox_workspace_write.network_access=true";
    let off = [
        "features.multi_agent=false",
        "features.multi_agent_v2=false",
    ];
    // An ordinary card: the network, subagents off.
    let card = request(Provider::Codex, SessionPhase::Execution);
    assert_eq!(codex_flags_of(&card), [network, off[0], off[1]]);
    // An epic's parent session: subagents on, the network too.
    let mut epic = request(Provider::Codex, SessionPhase::Execution);
    epic.contract_document = Some(format!("{SUBAGENTS_MARKER}\n# Epic").into_bytes());
    assert_eq!(
        codex_flags_of(&epic),
        [network, "features.multi_agent_v2=true"]
    );
    // A planning session never gets the network, and has subagents off.
    let plan = request(Provider::Codex, SessionPhase::Planning);
    assert_eq!(codex_flags_of(&plan), off);
    // The policy file closes the network, or lets ordinary cards keep Codex's own setting.
    set_user_policy(Some(crate::rap::scheduler::claude_policy::UserPolicy {
        codex_publish: false,
        codex_subagents: true,
        ..Default::default()
    }));
    assert!(codex_flags_of(&card).is_empty());
    set_user_policy(None);
    // Claude's agent takes no such flags.
    let claude = OWN_CLAUDE.env(&request(Provider::ClaudeCode, SessionPhase::Execution));
    assert!(
        claude
            .iter()
            .all(|(name, _)| name != crate::rap::acp_agent::CODEX_FLAGS)
    );
}
