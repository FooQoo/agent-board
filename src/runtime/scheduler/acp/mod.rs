//! The Agent Client Protocol driver. Instead of a provider's own CLI, the board starts an ACP
//! adapter and talks to it as an ACP client over the child's stdio, built on the
//! `agent-client-protocol` crate. The adapter of Claude and Codex is our own agent (`agboard acp
//! claude`, `agboard acp codex`, see `own`), the board's binary started again, which runs every
//! launch as a session (live, one-shot, and planning) on the provider's official CLI. An
//! external provider (Antigravity's `agy acp`, or one registered with `agboard provider`) runs
//! the command of its registry entry (see `external`). `driver::select` picks the driver.
//!
//! Who owns what. The server owns the child's stdio, so a server restart ends the session
//! (stdin closes and the adapter exits at once, measured), and the usual recovery then
//! resumes it from the saved native id, which is the ACP session id and the provider's own
//! session id: the client sends `session/resume` (else `session/load`) with it. The raw
//! JSON-RPC of both directions is appended to the attempt's log (see `transport`); sessions
//! saved before the ACP client took over keep their own log format, which the run log screen
//! still reads (see `runlog`); their ids resume as they are.

mod answers;
mod channel;
mod client;
mod deny;
mod external;
mod failure;
mod limit;
mod open;
mod own;
mod policy;
mod said;
mod session;
mod shell;
mod split;
mod steer;
mod told;
mod transport;
mod verdict;

use std::sync::Arc;
use std::thread::JoinHandle;

use serde_json::Value;

use crate::foundation::lang::Lang;

use self::channel::AcpDialect;
use super::claude_policy;
use super::driver::{Attach, LiveDriver};
use super::idle::{Process, close_when_idle};
use super::live::LiveInput;
use super::output::Observed;
use super::providers::ProviderCommand;
use super::runner::LaunchRequest;
use super::{Provider, SessionPhase};

pub(super) use external::{driver as external_driver, refusal as external_refusal};

pub(super) static CLAUDE: AcpDriver = AcpDriver {
    provider: Provider::ClaudeCode,
};
pub(super) static CODEX: AcpDriver = AcpDriver {
    provider: Provider::Codex,
};

pub(super) struct AcpDriver {
    pub(super) provider: Provider,
}

/// Why an external provider's session is held to the allow-list.
const NO_BOARD_SANDBOX: &str = "the agent does not run in a sandbox of the board's";

/// Which rules of the permission table judge a session's commands.
#[derive(Debug, PartialEq, Eq)]
enum Table {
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
    fn note(&self, lang: Lang) -> String {
        if lang == Lang::Ja {
            return match self {
                Self::Sandboxed => "権限: セッションは OS のサンドボックスの中で動くため、\
                    拒否のルールに当たらないコマンドはすべて許可されます。"
                    .to_owned(),
                Self::AllowList(reason) => {
                    let reason = if reason == NO_BOARD_SANDBOX {
                        "エージェントはボードが用意したサンドボックスでは動きません"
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

impl AcpDriver {
    /// The adapter to start: the board's own binary (`agboard` by name when it cannot be found,
    /// which then fails to start with the name in the error).
    fn program(&self) -> String {
        own::program().map_or_else(
            || crate::brand::COMMAND.to_owned(),
            |path| path.to_string_lossy().into_owned(),
        )
    }

    /// Which rules judge the session: the sandboxed ones when it runs inside an OS sandbox of
    /// the board's own making (our Codex agent in `workspace-write`, or our Claude agent when
    /// Claude Code's sandbox is available, the same check its launch makes). Any other adapter
    /// and a Claude run that fell back are held to the allow-list, with the reason.
    fn table(&self, request: &LaunchRequest) -> Table {
        if request.claim.phase != SessionPhase::Execution {
            return Table::Planning;
        }
        match self.provider {
            Provider::Codex => Table::Sandboxed,
            Provider::ClaudeCode => match claude_policy::launch_for(&request.claim.workspace) {
                claude_policy::Launch::Sandboxed { .. } => Table::Sandboxed,
                claude_policy::Launch::Fallback { reason, .. } => Table::AllowList(reason),
            },
            Provider::External(_) => Table::AllowList(NO_BOARD_SANDBOX.to_owned()),
        }
    }

    /// The permission mode the session runs in. Claude's adapter takes it with
    /// `session/set_mode`; Codex's takes it from `INITIAL_AGENT_MODE` (see `env`).
    fn mode(&self, phase: SessionPhase) -> Option<&'static str> {
        match (self.provider, phase) {
            (Provider::ClaudeCode, SessionPhase::Execution) => Some("acceptEdits"),
            (Provider::ClaudeCode, SessionPhase::Planning) => Some("plan"),
            (Provider::Codex | Provider::External(_), _) => None,
        }
    }
}

impl LiveDriver for AcpDriver {
    fn command(&self, request: &LaunchRequest) -> ProviderCommand {
        // An external provider runs the command it was registered with.
        if matches!(self.provider, Provider::External(_)) {
            return external::command(self.provider, request);
        }
        // Our own agent runs every launch as an ACP session, one-shot and planning included.
        ProviderCommand {
            program: self.program(),
            args: own::args(self.provider),
        }
    }

    fn env(&self, request: &LaunchRequest) -> Vec<(String, String)> {
        match self.provider {
            // The agent chooses the sandbox itself, from the mode and the workspace.
            Provider::Codex | Provider::ClaudeCode => own::env(request),
            Provider::External(_) => external::env(self.provider),
        }
    }

    fn attach(&self, attach: Attach<'_>) -> Option<JoinHandle<()>> {
        let Attach {
            child,
            request,
            prompt,
            new_session_prompt,
            hub,
            observed,
            done,
            log,
            board,
            lang,
        } = attach;
        let (commands, receiver) = tokio::sync::mpsc::unbounded_channel();
        let input = LiveInput::new(child.stdin.take()?, Arc::new(AcpDialect { commands }));
        let (transport, ended, written) =
            transport::lines(input.clone(), child.stdout.take()?, log).ok()?;
        hub.register(request.claim.work_id.0, input.clone());
        let process = Process::of(child.id());
        let (resume, queue_notes) = external::attach_settings(self.provider, log, lang);
        let table = self.table(request);
        transport::notice(log, "info", &table.note(lang));
        let session = client::Session {
            workspace: request.claim.workspace.clone(),
            native_id: request.claim.native_id.clone(),
            phase: request.claim.phase,
            sandboxed: table == Table::Sandboxed,
            mode: self.mode(request.claim.phase),
            prompt: prompt.to_owned(),
            new_session_prompt: new_session_prompt.map(str::to_owned),
            log: log.to_path_buf(),
            resume,
            queue_notes,
            board,
            lang,
        };
        let log = log.to_path_buf();
        Some(std::thread::spawn(move || {
            let closer = {
                let (input, observed, done) = (input.clone(), observed.clone(), done.clone());
                std::thread::spawn(move || close_when_idle(&input, &observed, &done, &process))
            };
            if let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                let ended = runtime.block_on(client::run(
                    transport,
                    session,
                    client::Wiring {
                        commands: receiver,
                        ended,
                        written,
                    },
                    observed.clone(),
                    input.clone(),
                ));
                if let Err(error) = ended {
                    failure::record(&error, &observed, &log, lang);
                }
            }
            // The connection is over: the child gets no more input.
            input.close();
            let _ = closer.join();
        }))
    }

    /// The session id is read from the log: the reply to `session/new`, or the first
    /// `session/update` of a session that was resumed.
    fn session_id(&self, line: &str) -> Option<String> {
        let value: Value = serde_json::from_str(line).ok()?;
        if value.get("method").is_none() {
            return value["result"]["sessionId"].as_str().map(str::to_owned);
        }
        if value["method"] == "session/update" {
            return value["params"]["sessionId"].as_str().map(str::to_owned);
        }
        None
    }

    fn exited_clean(&self, live: bool, success: bool, observed: &Observed) -> bool {
        (success
            || observed
                .idle_ended
                .load(std::sync::atomic::Ordering::SeqCst))
            && (!live || observed.turns_ended() > 0)
    }
}

#[cfg(test)]
mod parity;
#[cfg(test)]
mod tests;
