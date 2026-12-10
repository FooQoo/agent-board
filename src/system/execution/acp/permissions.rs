//! The inputs of the permission table for one launch, read once when it starts. The policy file
//! (`agent-policy.json`) is read here and nowhere else during a run: the board's verdicts on
//! the agent's requests (`policy::decide`), the flags our own Claude agent starts Claude Code
//! with, and the flags our own Codex agent starts Codex with all come from this one value, so
//! an edit of the file during a run cannot make them disagree. The next launch reads it again.

use std::path::Path;

use crate::foundation::lang::Lang;
use crate::system::permissions::{self, Launch, UserPolicy};
use crate::system::permissions::{codex_network, subagents};
use crate::system::scheduler::Provider;
use crate::system::scheduler::runner::LaunchRequest;
use crate::system::store::SessionPhase;

/// Why an external provider's session is held to the allow-list.
pub(super) const NO_BOARD_SANDBOX: &str = "the agent does not run in a sandbox of the board's";

/// Why a Codex session on Windows is held to the allow-list: the board asks Codex for its
/// `workspace-write` sandbox, but cannot tell whether Codex enforces one on this machine.
pub(super) const NO_CODEX_SANDBOX_WINDOWS: &str =
    "the board cannot confirm that Codex runs in a sandbox on Windows";

/// Which rules of the permission table judge a session's commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::system::execution) enum Table {
    /// Inside the OS sandbox: everything the deny list does not match.
    Sandboxed,
    /// Outside it, for the reason given: single commands of the allow-list and read-only ones.
    AllowList(String),
    /// A planning session: the board's commands and read-only looks.
    Planning,
}

impl Table {
    /// The line of the run log that says which rules decide, and why, in `lang`. A sandbox
    /// probe's reason names programs and their errors, so it keeps its text.
    pub(super) fn note(&self, lang: Lang) -> String {
        if lang == Lang::Ja {
            return match self {
                Self::Sandboxed => "権限: セッションは OS のサンドボックスの中で動くため、\
                    拒否のルールに当たらないコマンドはすべて許可されます。"
                    .to_owned(),
                Self::AllowList(reason) => {
                    let reason = if reason == NO_BOARD_SANDBOX {
                        "エージェントはボードが用意したサンドボックスでは動きません"
                    } else if reason == NO_CODEX_SANDBOX_WINDOWS {
                        "Windows で Codex がサンドボックスの中で動くことをボードは確認できません"
                    } else {
                        reason.as_str()
                    };
                    format!(
                        "権限: セッションは OS のサンドボックスなしで動くため({reason})、\
                     許可リストにある単独のコマンドと読み取り専用のコマンドだけが許可されます。\
                     コマンドのつなぎ、パイプ、ループ、置換は拒否されます。"
                    )
                }
                Self::Planning => "権限: 計画のセッションは、ボードのコマンド、読み取り専用の \
                    git コマンド、読み取り専用のコマンドだけを実行でき、ファイルは編集しません。"
                    .to_owned(),
            };
        }
        match self {
            Self::Sandboxed => "Permissions: the session runs inside the OS sandbox, so every \
                command is allowed unless a deny rule matches it."
                .to_owned(),
            Self::AllowList(reason) => format!(
                "Permissions: the session runs without the OS sandbox ({reason}), so only \
                 single commands of the allow-list and read-only commands are allowed; chains, \
                 pipes, loops and substitutions are denied."
            ),
            Self::Planning => "Permissions: a planning session may run only the board's \
                commands, read-only git commands and read-only commands, and edits no files."
                .to_owned(),
        }
    }
}

/// The inputs of the permission table for one launch.
#[derive(Clone, Debug)]
pub(in crate::system::execution) struct Permissions {
    pub(super) phase: SessionPhase,
    /// The user's policy file, as it was when the launch started.
    pub(super) user: UserPolicy,
    pub(super) table: Table,
    /// The flags our own Claude agent starts Claude Code with in an execution session: the
    /// sandbox settings, or the allow-list of the fallback (`permissions::Launch::args`).
    claude_args: Option<Vec<String>>,
}

impl Permissions {
    /// The permissions of `request`, with the policy file of `data_dir` (the data directory in
    /// use when `None`) read once.
    pub(in crate::system::execution) fn of(
        request: &LaunchRequest,
        data_dir: Option<&Path>,
    ) -> Self {
        let claim = &request.claim;
        Self::with(
            claim.provider,
            claim.phase,
            &claim.workspace,
            data_dir,
            permissions::user_policy(data_dir),
        )
    }

    /// The permissions of a launch of `provider` in `phase` and `workspace` under `user`. Our
    /// Codex agent runs every execution session in its `workspace-write` sandbox; our Claude
    /// agent runs in Claude Code's sandbox when it is available (the same launch decides the
    /// table and the flags); any other agent is held to the allow-list.
    pub(super) fn with(
        provider: Provider,
        phase: SessionPhase,
        workspace: &Path,
        data_dir: Option<&Path>,
        user: UserPolicy,
    ) -> Self {
        let launch = (provider == Provider::ClaudeCode && phase == SessionPhase::Execution)
            .then(|| permissions::launch_with(workspace, data_dir, &user));
        let table = match (phase, provider, &launch) {
            (SessionPhase::Planning, _, _) => Table::Planning,
            // Codex enforces its own sandbox. On Windows the board cannot tell whether it does, so
            // the session is held to the allow-list and the run log says why.
            (_, Provider::Codex, _) if cfg!(windows) => {
                Table::AllowList(NO_CODEX_SANDBOX_WINDOWS.to_owned())
            }
            (_, Provider::Codex, _) => Table::Sandboxed,
            (_, Provider::ClaudeCode, Some(Launch::Fallback { reason, .. })) => {
                Table::AllowList(reason.clone())
            }
            (_, Provider::ClaudeCode, _) => Table::Sandboxed,
            (_, Provider::External(_), _) => Table::AllowList(NO_BOARD_SANDBOX.to_owned()),
        };
        Self {
            phase,
            user,
            table,
            claude_args: launch.map(|launch| launch.args()),
        }
    }

    /// Whether the session runs inside an OS sandbox the board set up.
    pub(super) fn sandboxed(&self) -> bool {
        self.table == Table::Sandboxed
    }

    /// The flags our own Claude agent starts Claude Code with, as the board decided them; `None`
    /// outside a Claude execution session.
    pub(super) fn claude_args(&self) -> Option<&[String]> {
        self.claude_args.as_deref()
    }

    /// The `-c` flags our own Codex agent starts Codex with: the network, when the policy opens
    /// it, and the subagent setting.
    pub(super) fn codex_flags(&self, request: &LaunchRequest) -> Vec<String> {
        let mut flags = codex_network::exec_flags(&self.user, self.phase);
        flags.extend(subagents::codex_flags(request, &self.user));
        flags
    }

    /// The permissions of a test session in `phase`: inside the sandbox or outside it, under
    /// the policy `permissions::tests::set_user_policy` gave.
    #[cfg(test)]
    pub(super) fn session(phase: SessionPhase, sandboxed: bool) -> Self {
        let table = match (phase, sandboxed) {
            (SessionPhase::Planning, _) => Table::Planning,
            (_, true) => Table::Sandboxed,
            (_, false) => Table::AllowList("test".to_owned()),
        };
        Self::test(phase, table, permissions::user_policy(None))
    }

    /// The permissions of a test session: `table` and `user` as given.
    #[cfg(test)]
    pub(super) fn test(phase: SessionPhase, table: Table, user: UserPolicy) -> Self {
        Self {
            phase,
            user,
            table,
            claude_args: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn the_table_and_the_flags_of_claude_come_from_one_launch() {
        let ws = Path::new("/ws");
        let on = Permissions::with(
            Provider::ClaudeCode,
            SessionPhase::Execution,
            ws,
            None,
            UserPolicy::default(),
        );
        assert_eq!(on.table, Table::Sandboxed);
        assert_eq!(on.claude_args().unwrap()[0], "--settings");
        // The policy turns the sandbox off: the same launch holds the table to the allow-list
        // and starts Claude Code with the allow-list.
        let off = Permissions::with(
            Provider::ClaudeCode,
            SessionPhase::Execution,
            ws,
            None,
            UserPolicy {
                sandbox: false,
                ..UserPolicy::default()
            },
        );
        assert!(
            matches!(&off.table, Table::AllowList(reason) if reason.contains("\"off\"")),
            "{:?}",
            off.table
        );
        assert_eq!(off.claude_args().unwrap()[0], "--allowedTools");
        // A planning session and the other agents get no Claude flags.
        let plan = Permissions::with(
            Provider::ClaudeCode,
            SessionPhase::Planning,
            ws,
            None,
            UserPolicy::default(),
        );
        assert_eq!((plan.table, plan.claude_args), (Table::Planning, None));
        let codex = Permissions::with(
            Provider::Codex,
            SessionPhase::Execution,
            ws,
            None,
            UserPolicy::default(),
        );
        assert_eq!((codex.table, codex.claude_args), (Table::Sandboxed, None));
    }

    /// The launch of attempt `epoch` of a session in `phase`, resuming `native_id` when set.
    fn launch(
        provider: Provider,
        phase: SessionPhase,
        epoch: i64,
        native_id: Option<&str>,
    ) -> LaunchRequest {
        use crate::system::scheduler::Claim;
        use crate::system::store::{AttemptId, SessionId, WorkId};
        LaunchRequest {
            claim: Claim {
                work_id: WorkId(1),
                session_id: SessionId(1),
                attempt_id: AttemptId(epoch),
                epoch,
                phase,
                provider,
                workspace: "/ws".into(),
                contract_id: None,
                native_id: native_id.map(str::to_owned),
            },
            contract_document: None,
            is_direct_execution: false,
            connection_secret: None,
        }
    }

    #[test]
    fn a_card_run_gets_the_execution_rules_on_its_first_start_its_retry_and_its_resume() {
        use crate::foundation::lang::Lang;
        for provider in [Provider::ClaudeCode, Provider::Codex] {
            let exec = SessionPhase::Execution;
            for request in [
                launch(provider, exec, 1, None),
                launch(provider, exec, 2, None),
                launch(provider, exec, 3, Some("saved")),
            ] {
                let table = Permissions::of(&request, None).table;
                assert_ne!(table, Table::Planning, "{:?}", request.claim);
                for lang in [Lang::En, Lang::Ja] {
                    let note = table.note(lang);
                    assert!(
                        !note.contains("planning session") && !note.contains("計画のセッション"),
                        "{note}"
                    );
                }
            }
            // A request's planning run keeps the planning rules, first and resumed.
            let plan = SessionPhase::Planning;
            for request in [
                launch(provider, plan, 1, None),
                launch(provider, plan, 2, Some("saved")),
            ] {
                assert_eq!(Permissions::of(&request, None).table, Table::Planning);
            }
        }
    }
}
