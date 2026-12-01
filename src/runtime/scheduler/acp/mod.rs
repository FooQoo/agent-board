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

impl AcpDriver {
    /// The adapter to start: the board's own binary (`agboard` by name when it cannot be found,
    /// which then fails to start with the name in the error).
    fn program(&self) -> String {
        own::program().map_or_else(
            || crate::brand::COMMAND.to_owned(),
            |path| path.to_string_lossy().into_owned(),
        )
    }

    /// Whether the session runs inside an OS sandbox of the board's own making: our Codex agent
    /// in `workspace-write`, or our Claude agent when Claude Code's sandbox is available. Any
    /// other adapter, a planning session, and a Claude run that fell back to the allow-list are
    /// held to the table's allow-list instead.
    fn sandboxed(&self, request: &LaunchRequest) -> bool {
        if request.claim.phase != SessionPhase::Execution {
            return false;
        }
        match self.provider {
            Provider::Codex => true,
            Provider::ClaudeCode => matches!(
                claude_policy::launch_for(&request.claim.workspace),
                claude_policy::Launch::Sandboxed { .. }
            ),
            Provider::External(_) => false,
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
        } = attach;
        let (commands, receiver) = tokio::sync::mpsc::unbounded_channel();
        let input = LiveInput::new(child.stdin.take()?, Arc::new(AcpDialect { commands }));
        let (transport, ended, written) =
            transport::lines(input.clone(), child.stdout.take()?, log).ok()?;
        hub.register(request.claim.work_id.0, input.clone());
        let process = Process::of(child.id());
        let (resume, queue_notes) = external::attach_settings(self.provider, log);
        let session = client::Session {
            workspace: request.claim.workspace.clone(),
            native_id: request.claim.native_id.clone(),
            phase: request.claim.phase,
            sandboxed: self.sandboxed(request),
            mode: self.mode(request.claim.phase),
            prompt: prompt.to_owned(),
            new_session_prompt: new_session_prompt.map(str::to_owned),
            log: log.to_path_buf(),
            resume,
            queue_notes,
            board,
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
                    failure::record(&error, &observed, &log);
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
