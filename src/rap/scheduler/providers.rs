use serde_json::Value;

use super::{LaunchRequest, Provider};
use super::{claude_policy, codex_network};
use crate::rap::SessionPhase;
use crate::rap::worktree::sandbox::{git_writable_roots, writable_roots_override};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderCommand {
    pub program: String,
    pub args: Vec<String>,
}

/// The `-c` flag that lets a Codex execution session in a card's git worktree commit: the git
/// folders of the main repository that a linked worktree writes to. Nothing for a normal
/// checkout or a read-only planning session.
fn git_root_overrides(request: &LaunchRequest) -> Vec<String> {
    if request.claim.phase != SessionPhase::Execution {
        return Vec::new();
    }
    let roots = git_writable_roots(&request.claim.workspace);
    if roots.is_empty() {
        return Vec::new();
    }
    vec!["-c".into(), writable_roots_override(&roots)]
}

/// Builds the non-interactive CLI invocation for Codex or Claude Code from a
/// claimed RAP launch request, honoring planning vs. execution and resume.
pub fn build_provider_command(request: &LaunchRequest, prompt: &str) -> ProviderCommand {
    let ws = request.claim.workspace.to_string_lossy().into_owned();
    match request.claim.provider {
        Provider::Codex => {
            if let Some(native_id) = &request.claim.native_id {
                // `codex exec resume` rejects `-s` and `-C`; the sandbox is set with `-c`, and
                // the working directory is the child's own.
                let sandbox = match request.claim.phase {
                    SessionPhase::Planning => "read-only",
                    SessionPhase::Execution => "workspace-write",
                };
                let mut args = vec![
                    "exec".into(),
                    "resume".into(),
                    "-c".into(),
                    format!("sandbox_mode=\"{sandbox}\""),
                ];
                args.extend(git_root_overrides(request));
                args.extend(codex_network::exec_flags(request.claim.phase));
                args.extend(super::subagents::codex_flags(request));
                args.extend([native_id.clone(), "--json".into(), prompt.into()]);
                ProviderCommand {
                    program: "codex".into(),
                    args,
                }
            } else {
                let sandbox = match request.claim.phase {
                    SessionPhase::Planning => "read-only",
                    SessionPhase::Execution => "workspace-write",
                };
                let mut args = vec!["exec".into(), "--json".into(), "-s".into(), sandbox.into()];
                args.extend(git_root_overrides(request));
                args.extend(codex_network::exec_flags(request.claim.phase));
                args.extend(super::subagents::codex_flags(request));
                args.extend(["-C".into(), ws, prompt.into()]);
                ProviderCommand {
                    program: "codex".into(),
                    args,
                }
            }
        }
        // Never built for a launch: an external provider runs over ACP, with the command of
        // its registry entry.
        Provider::External(id) => ProviderCommand {
            program: id.slug().to_owned(),
            args: Vec::new(),
        },
        Provider::ClaudeCode => {
            let mode = match request.claim.phase {
                SessionPhase::Planning => "plan",
                SessionPhase::Execution => "acceptEdits",
            };
            let mut args = vec!["-p".into()];
            if let Some(native_id) = &request.claim.native_id {
                args.push("--resume".into());
                args.push(native_id.clone());
            }
            if request.claim.phase == SessionPhase::Execution {
                // Placed before `--permission-mode`: `--allowedTools` (the fallback) is
                // variadic, so the flag that follows it keeps the prompt from being read as one
                // more tool.
                args.extend(claude_policy::launch_for(&request.claim.workspace).args());
            }
            args.extend([
                "--permission-mode".into(),
                mode.into(),
                "--output-format".into(),
                "stream-json".into(),
                "--verbose".into(),
                prompt.into(),
            ]);
            ProviderCommand {
                program: "claude".into(),
                args,
            }
        }
    }
}

/// Extracts the native session/thread identifier from a provider JSONL event line.
pub fn extract_session_id(provider: Provider, line: &str) -> Option<String> {
    let value: Value = serde_json::from_str(line).ok()?;
    match provider {
        Provider::Codex => {
            if value.get("type").and_then(Value::as_str) == Some("thread.started") {
                return value
                    .get("thread_id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
            }
            None
        }
        Provider::ClaudeCode => {
            if value.get("type").and_then(Value::as_str) == Some("system")
                && value.get("subtype").and_then(Value::as_str) == Some("init")
            {
                return value
                    .get("session_id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
            }
            None
        }
        // The ACP client reads the session id of an external provider.
        Provider::External(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::fs;

    use super::*;
    use crate::rap::scheduler::{
        AdapterError, Claim, LaunchHandle, ProbeState, ProcessIdentity, ProviderAdapter, RapRunner,
        SchedulerStore, StoppedOutcome,
    };
    use crate::rap::{BoardLane, ContractId, EvidenceKind, NewWork, RapStore, WorkKind, WorkPhase};

    struct ScriptedClaudeAdapter {
        commands: RefCell<Vec<ProviderCommand>>,
        next_handle: RefCell<LaunchHandle>,
        probes: RefCell<HashMap<i64, ProbeState>>,
    }

    impl ProviderAdapter for ScriptedClaudeAdapter {
        fn start_session(&self, request: &LaunchRequest) -> Result<LaunchHandle, AdapterError> {
            let prompt = request
                .contract_document
                .as_deref()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_else(|| "plan".into());
            self.commands
                .borrow_mut()
                .push(build_provider_command(request, &prompt));
            Ok(self.next_handle.borrow().clone())
        }

        fn probe_session(&self, claim: &Claim, _process: Option<&ProcessIdentity>) -> ProbeState {
            self.probes
                .borrow()
                .get(&claim.attempt_id.0)
                .cloned()
                .unwrap_or(ProbeState::Unknown)
        }
    }

    fn request_in(
        workspace: &std::path::Path,
        phase: SessionPhase,
        native_id: Option<&str>,
    ) -> LaunchRequest {
        use crate::rap::{AttemptId, SessionId, WorkId};
        LaunchRequest {
            claim: Claim {
                work_id: WorkId(1),
                session_id: SessionId(1),
                attempt_id: AttemptId(1),
                epoch: 1,
                phase,
                provider: Provider::Codex,
                workspace: workspace.to_path_buf(),
                contract_id: None,
                native_id: native_id.map(str::to_owned),
            },
            contract_document: None,
            is_direct_execution: true,
            connection_secret: None,
        }
    }

    #[test]
    fn a_codex_session_whose_brief_asks_for_subagents_turns_them_on() {
        use crate::rap::scheduler::SUBAGENTS_MARKER;
        let ws = tempfile::tempdir().unwrap();
        let has_flag = |args: &[String]| {
            args.windows(2)
                .any(|pair| pair[0] == "-c" && pair[1] == "features.multi_agent_v2=true")
        };
        for native in [None, Some("abc")] {
            let mut request = request_in(ws.path(), SessionPhase::Execution, native);
            let off = |args: &[String]| {
                [
                    "features.multi_agent=false",
                    "features.multi_agent_v2=false",
                ]
                .iter()
                .all(|flag| {
                    args.windows(2)
                        .any(|pair| pair[0] == "-c" && pair[1] == *flag)
                })
            };
            assert!(!has_flag(&build_provider_command(&request, "go").args));
            assert!(!has_flag(&super::super::codex_live::command(&request).args));
            // Outside an epic's parent session both names of the feature are turned off, on
            // the `exec`, `exec resume`, and app-server launches.
            assert!(off(&build_provider_command(&request, "go").args));
            assert!(off(&super::super::codex_live::command(&request).args));
            let planning = request_in(ws.path(), SessionPhase::Planning, native);
            assert!(off(&build_provider_command(&planning, "go").args));
            request.contract_document = Some(format!("{SUBAGENTS_MARKER}\n# Epic").into_bytes());
            assert!(has_flag(&build_provider_command(&request, "go").args));
            assert!(!off(&build_provider_command(&request, "go").args));
            // The global flag comes before the subcommand of the live session.
            let live = super::super::codex_live::command(&request).args;
            assert!(has_flag(&live) && live[2] == "app-server", "{live:?}");
        }
    }

    #[test]
    fn a_codex_run_in_a_linked_worktree_may_write_the_git_folders_it_commits_to() {
        let root = tempfile::tempdir().unwrap();
        let common = root.path().join("repo").join(".git");
        let gitdir = common.join("worktrees").join("t1");
        for dir in ["objects", "refs", "logs"] {
            fs::create_dir_all(common.join(dir)).unwrap();
        }
        fs::create_dir_all(&gitdir).unwrap();
        let ws = root.path().join("wt");
        fs::create_dir(&ws).unwrap();
        fs::write(ws.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();
        let flag = |args: &[String]| {
            args.iter()
                .find(|a| a.starts_with("sandbox_workspace_write.writable_roots="))
                .cloned()
        };
        let fresh = build_provider_command(&request_in(&ws, SessionPhase::Execution, None), "go");
        let roots = flag(&fresh.args).expect("a fresh run gets the roots");
        assert!(
            roots.contains("worktrees/t1") && roots.contains("/objects"),
            "{roots}"
        );
        let resumed =
            build_provider_command(&request_in(&ws, SessionPhase::Execution, Some("abc")), "go");
        assert_eq!(flag(&resumed.args), Some(roots));
        // A read-only planning session and a normal checkout need nothing.
        let planning = build_provider_command(&request_in(&ws, SessionPhase::Planning, None), "go");
        assert!(flag(&planning.args).is_none());
        let plain = root.path().join("plain");
        fs::create_dir_all(plain.join(".git")).unwrap();
        let normal =
            build_provider_command(&request_in(&plain, SessionPhase::Execution, None), "go");
        assert!(flag(&normal.args).is_none());
    }

    #[test]
    fn builds_commands_and_parses_native_ids_for_codex_and_claude() {
        let codex_line =
            r#"{"type":"thread.started","thread_id":"01a21f18-4e06-7920-bbe0-005e3d4c8226"}"#;
        assert_eq!(
            extract_session_id(Provider::Codex, codex_line).as_deref(),
            Some("01a21f18-4e06-7920-bbe0-005e3d4c8226")
        );
        let claude_line = r#"{"type":"system","subtype":"init","session_id":"99c4ea71-9830-45ee-88fc-699d5d442895"}"#;
        assert_eq!(
            extract_session_id(Provider::ClaudeCode, claude_line).as_deref(),
            Some("99c4ea71-9830-45ee-88fc-699d5d442895")
        );
    }

    #[test]
    fn claude_code_runs_full_plan_handoff_qa_recovery_and_contract_completion() {
        let root = tempfile::tempdir().unwrap();
        let ws = root.path().join("repo");
        fs::create_dir(&ws).unwrap();
        let db = root.path().join("rap.db");
        let store = RapStore::open(&db).unwrap();
        let scheduler = SchedulerStore::new(store.clone());

        let work = store
            .create_work(NewWork {
                project_id: "demo",
                workspace: &ws,
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "Claude integration",
                rank: 1,
            })
            .unwrap()
            .id;
        scheduler
            .configure_work(work, Provider::ClaudeCode, true)
            .unwrap();

        let adapter = ScriptedClaudeAdapter {
            commands: RefCell::new(Vec::new()),
            next_handle: RefCell::new(LaunchHandle {
                process: ProcessIdentity {
                    pid: 7001,
                    fingerprint: "cc-plan".into(),
                },
                native_id: Some("cc-sess-plan".into()),
            }),
            probes: RefCell::new(HashMap::new()),
        };
        let runner = RapRunner::new(&store, &scheduler, &adapter);

        // 1. Planning with `--permission-mode plan`.
        let plan_claim = runner
            .dispatch_next(10, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert!(adapter.commands.borrow()[0].args.contains(&"plan".into()));
        adapter.probes.borrow_mut().insert(
            plan_claim.attempt_id.0,
            ProbeState::Stopped {
                outcome: StoppedOutcome::PlanReady,
                plan_bytes: Some(b"# Claude Plan".to_vec()),
                native_id: None,
            },
        );
        runner.reconcile().unwrap();
        let rev_id = store.work(work).unwrap().current_revision_id.unwrap();
        let contract = store
            .approve_plan_revision(work, rev_id, "human", 15)
            .unwrap();

        // 2. Separate execution session with `--permission-mode acceptEdits`.
        *adapter.next_handle.borrow_mut() = LaunchHandle {
            process: ProcessIdentity {
                pid: 7002,
                fingerprint: "cc-exec".into(),
            },
            native_id: Some("cc-sess-exec".into()),
        };
        let exec_claim = runner
            .dispatch_next(16, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_ne!(exec_claim.session_id, plan_claim.session_id);
        assert!(
            adapter.commands.borrow()[1]
                .args
                .contains(&"acceptEdits".into())
        );
        {
            let commands = adapter.commands.borrow();
            let args = &commands[1].args;
            // The sandbox replaces the allow-list: its policy comes as one `--settings` JSON.
            assert!(!args.contains(&"--allowedTools".into()));
            let flag = args.iter().position(|a| a == "--settings").unwrap();
            let policy: Value = serde_json::from_str(&args[flag + 1]).unwrap();
            assert_eq!(policy["sandbox"]["enabled"], true);
            assert!(args[flag + 2].starts_with("--"));
            assert!(!args.iter().any(|a| a.contains("dangerously")));
            // The planning session runs in plan mode and gets no allowlist.
            assert!(!commands[0].args.contains(&"--settings".into()));
        }

        // 3. Question pause -> reopen DB (restart recovery) -> answer -> resume with `--resume`.
        let q = store
            .ask_question(work, exec_claim.session_id, "Proceed?", 17)
            .unwrap();
        scheduler
            .confirm_stopped(&exec_claim, StoppedOutcome::AwaitingInput)
            .unwrap();
        let reopened = RapStore::open(&db).unwrap();
        let reopened_sched = SchedulerStore::new(reopened.clone());
        reopened.answer_question(q.id, "Yes", "human", 18).unwrap();
        reopened
            .deliver_answer(q.id, exec_claim.session_id, 19)
            .unwrap();

        let runner2 = RapRunner::new(&reopened, &reopened_sched, &adapter);
        let resumed = runner2
            .dispatch_next(20, &[Provider::ClaudeCode])
            .unwrap()
            .unwrap();
        assert_eq!(resumed.session_id, exec_claim.session_id);
        assert_eq!(resumed.epoch, 2);
        assert!(
            adapter.commands.borrow()[2]
                .args
                .contains(&"--resume".into())
        );
        // Old attempt update is rejected.
        assert!(
            reopened_sched
                .confirm_stopped(&exec_claim, StoppedOutcome::Verify)
                .is_err()
        );

        // 4. Finish execution, record evidence for current contract, and complete.
        reopened_sched
            .confirm_stopped(&resumed, StoppedOutcome::Verify)
            .unwrap();
        assert_eq!(reopened.work(work).unwrap().phase, WorkPhase::Verifying);
        reopened
            .record_evidence(
                work,
                ContractId(contract.id.0),
                EvidenceKind::Verification,
                "tests passed",
                None,
                21,
            )
            .unwrap();
        reopened
            .record_evidence(
                work,
                ContractId(contract.id.0),
                EvidenceKind::FinalResult,
                "final",
                None,
                22,
            )
            .unwrap();
        assert_eq!(reopened.complete_work(work).unwrap().lane, BoardLane::Done);
    }
}
