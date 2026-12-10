use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::permissions::{NO_BOARD_SANDBOX, Table};
use super::*;
use crate::foundation::lang::Lang;
use crate::system::execution::acp::transport::LOG_MARKER;
use crate::system::execution::output::session_id_in;
use crate::system::scheduler::Claim;
use crate::system::{store::AttemptId, store::SessionId, store::WorkId};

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

/// The permissions the worker reads for `request`.
fn permissions(request: &LaunchRequest) -> Permissions {
    Permissions::of(request, None)
}

/// The environment our own agent gets for `request`.
fn env_of(driver: &AcpDriver, request: &LaunchRequest) -> Vec<(String, String)> {
    driver.env(request, &permissions(request))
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
fn a_saved_log_gives_its_session_id_and_a_log_of_an_older_format_gives_none() {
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
    // A log of the older format has no ACP reply: its id was saved with the run already.
    let older = dir.path().join("older.jsonl");
    std::fs::write(
        &older,
        "{\"type\":\"thread.started\",\"thread_id\":\"t-1\"}\n",
    )
    .unwrap();
    assert_eq!(session_id_in(&older, Provider::Codex), None);
}

#[test]
fn the_launch_is_our_own_agent_with_the_mode_of_its_phase() {
    let exec = request(Provider::Codex, SessionPhase::Execution);
    let command = CODEX.command(&exec);
    assert_eq!(command.args, ["acp", "codex"]);
    let env = env_of(&CODEX, &exec);
    assert!(env.contains(&(
        "INITIAL_AGENT_MODE".to_owned(),
        "workspace-write".to_owned()
    )));
    let plan = request(Provider::Codex, SessionPhase::Planning);
    assert_eq!(env_of(&CODEX, &plan)[0].1, "read-only");
    let claude = request(Provider::ClaudeCode, SessionPhase::Execution);
    assert_eq!(CLAUDE.command(&claude).args, ["acp", "claude"]);
    assert_eq!(CLAUDE.mode(SessionPhase::Execution), Some("acceptEdits"));
    assert_eq!(CLAUDE.mode(SessionPhase::Planning), Some("plan"));
}

#[test]
fn our_claude_agent_gets_the_flags_the_board_judges_by() {
    use crate::system::providers::acp_agent::CLAUDE_LAUNCH;
    let exec = request(Provider::ClaudeCode, SessionPhase::Execution);
    let env = env_of(&CLAUDE, &exec);
    let (_, value) = env
        .iter()
        .find(|(name, _)| name == CLAUDE_LAUNCH)
        .expect("the flags of the board");
    let args: Vec<String> = serde_json::from_str(value).unwrap();
    assert_eq!(args, permissions(&exec).claude_args().unwrap());
    assert_eq!(args[0], "--settings");
    // A planning session starts in `plan` mode, with no such flags.
    let plan = env_of(
        &CLAUDE,
        &request(Provider::ClaudeCode, SessionPhase::Planning),
    );
    assert!(plan.iter().all(|(name, _)| name != CLAUDE_LAUNCH));
}

#[test]
fn every_launch_of_a_built_in_provider_is_a_session_of_our_own_agent() {
    use crate::system::execution::driver::select;
    for (provider, name) in [(Provider::Codex, "codex"), (Provider::ClaudeCode, "claude")] {
        for phase in [SessionPhase::Execution, SessionPhase::Planning] {
            let command = select(provider).command(&request(provider, phase));
            assert_eq!(command.args, ["acp", name], "{provider:?} {phase:?}");
        }
    }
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
    let env = env_of(&CODEX, request);
    let (_, value) = env
        .iter()
        .find(|(name, _)| name == crate::system::providers::acp_agent::CODEX_FLAGS)
        .expect("the flags of the board");
    let flags: Vec<String> = serde_json::from_str(value).unwrap();
    flags.chunks(2).map(|pair| pair[1].clone()).collect()
}

#[test]
fn our_codex_agent_gets_the_network_and_the_subagent_setting_the_hand_written_driver_gave() {
    use crate::system::execution::SUBAGENTS_MARKER;
    use crate::system::permissions::tests::set_user_policy;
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
    set_user_policy(Some(crate::system::permissions::UserPolicy {
        codex_publish: false,
        codex_subagents: true,
        ..Default::default()
    }));
    assert!(codex_flags_of(&card).is_empty());
    set_user_policy(None);
    // Claude's agent takes no such flags.
    let claude = env_of(
        &CLAUDE,
        &request(Provider::ClaudeCode, SessionPhase::Execution),
    );
    assert!(
        claude
            .iter()
            .all(|(name, _)| name != crate::system::providers::acp_agent::CODEX_FLAGS)
    );
}

#[test]
fn the_run_log_says_which_permission_rules_decide_and_why() {
    // Our own Codex agent runs in `workspace-write`; Claude, where its sandbox runs.
    assert_eq!(
        permissions(&request(Provider::Codex, SessionPhase::Execution)).table,
        Table::Sandboxed
    );
    assert_eq!(
        permissions(&request(Provider::ClaudeCode, SessionPhase::Execution)).table,
        Table::Sandboxed
    );
    assert_eq!(
        permissions(&request(Provider::Codex, SessionPhase::Planning)).table,
        Table::Planning
    );
    assert!(
        Table::Sandboxed
            .note(Lang::En)
            .contains("inside the OS sandbox")
    );
    let fallback = Table::AllowList("the sandbox probe failed".to_owned()).note(Lang::En);
    assert!(
        fallback.contains("without the OS sandbox (the sandbox probe failed)"),
        "{fallback}"
    );
    assert!(fallback.contains("loops"), "{fallback}");
    assert!(Table::Planning.note(Lang::En).contains("planning session"));
}

#[test]
fn a_card_run_gets_the_execution_rules_on_its_first_start_its_retry_and_its_resume() {
    for provider in [Provider::ClaudeCode, Provider::Codex] {
        let first = request(provider, SessionPhase::Execution);
        let mut retry = first.clone();
        retry.claim.attempt_id = AttemptId(2);
        retry.claim.epoch = 2;
        let mut resume = first.clone();
        resume.claim.attempt_id = AttemptId(3);
        resume.claim.epoch = 3;
        resume.claim.native_id = Some("saved".to_owned());
        for launch in [&first, &retry, &resume] {
            let table = permissions(launch).table;
            assert_ne!(table, Table::Planning, "{provider:?} {:?}", launch.claim);
            for lang in [Lang::En, Lang::Ja] {
                let note = table.note(lang);
                assert!(
                    !note.contains("planning session") && !note.contains("計画のセッション"),
                    "{note}"
                );
            }
        }
        // A request's planning run keeps the planning rules, first and resumed.
        let plan = request(provider, SessionPhase::Planning);
        let mut answered = plan.clone();
        answered.claim.epoch = 2;
        answered.claim.native_id = Some("saved".to_owned());
        for launch in [&plan, &answered] {
            assert_eq!(permissions(launch).table, Table::Planning);
        }
    }
}

#[test]
fn the_permission_note_follows_the_board_language() {
    assert!(
        Table::Sandboxed
            .note(Lang::Ja)
            .starts_with("権限: セッションは OS のサンドボックスの中で動く")
    );
    assert!(
        Table::Planning
            .note(Lang::Ja)
            .contains("計画のセッションは、ボードのコマンド、読み取り専用の git コマンド")
    );
    // The board's own reason is translated; a probe's reason keeps its text.
    let external = Table::AllowList(NO_BOARD_SANDBOX.to_owned()).note(Lang::Ja);
    assert!(
        external.contains("(エージェントはボードが用意したサンドボックスでは動きません)"),
        "{external}"
    );
    let probe = Table::AllowList("the sandbox probe failed".to_owned()).note(Lang::Ja);
    assert!(probe.contains("(the sandbox probe failed)"), "{probe}");
    assert!(probe.contains("パイプ"), "{probe}");
}

#[test]
fn the_usage_limit_line_follows_the_board_language() {
    let error = agent_client_protocol::Error::internal_error();
    let until = 1_800_000_000;
    let english = limit::limit_text(&error, until, Lang::En);
    assert!(english.starts_with("The provider's usage limit was reached"));
    assert!(
        english.ends_with("starts again at 2027-01-15 08:00 UTC."),
        "{english}"
    );
    let japanese = limit::limit_text(&error, until, Lang::Ja);
    assert!(
        japanese.starts_with("プロバイダーの使用量の上限に達しました("),
        "{japanese}"
    );
    let local = chrono::DateTime::from_timestamp(until, 0)
        .unwrap()
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d %H:%M")
        .to_string();
    assert!(
        japanese.ends_with(&format!("実行は待機し、{local} に再開します。")),
        "{japanese}"
    );
}
