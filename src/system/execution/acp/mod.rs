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
mod permissions;
mod policy;
mod said;
mod session;
mod shell;
mod split;
mod steer;
mod told;
mod transport;
mod usage;
mod verdict;

use std::sync::Arc;
use std::thread::JoinHandle;

use serde_json::Value;

use self::channel::AcpDialect;
use super::driver::Attach;
use super::idle::{Process, close_when_idle};
use super::live::LiveInput;
use super::output::Observed;
use super::providers::ProviderCommand;
use super::runner::LaunchRequest;
use super::{Provider, SessionPhase};

pub(super) use external::{driver as external_driver, refusal as external_refusal};
pub(super) use permissions::Permissions;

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

    /// The permission mode the session runs in. Claude's adapter takes it with
    /// `session/set_mode`; Codex's takes it from `INITIAL_AGENT_MODE` (see `env`).
    fn mode(&self, phase: SessionPhase) -> Option<&'static str> {
        match (self.provider, phase) {
            (Provider::ClaudeCode, SessionPhase::Execution) => Some("acceptEdits"),
            (Provider::ClaudeCode, SessionPhase::Planning) => Some("plan"),
            (Provider::Codex | Provider::External(_), _) => None,
        }
    }

    /// The program and arguments to start for `request`. The environment of a launch is the
    /// same for every provider: the connection secret and what `env` adds (see the worker).
    pub(super) fn command(&self, request: &LaunchRequest) -> ProviderCommand {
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

    /// Environment variables the child gets besides the connection secret.
    pub(super) fn env(
        &self,
        request: &LaunchRequest,
        permissions: &Permissions,
    ) -> Vec<(String, String)> {
        match self.provider {
            // The agent starts its CLI with the flags of the board's permissions.
            Provider::Codex | Provider::ClaudeCode => own::env(request, permissions),
            Provider::External(_) => external::env(self.provider),
        }
    }

    /// Open the live channel on the child's stdin, start the session with the prompt, register
    /// the channel in the hub, and start the thread that closes stdin when the turns are over.
    /// Returns that thread, joined when the child has exited; `None` when the session could
    /// not be set up.
    pub(super) fn attach(&self, attach: Attach<'_>) -> Option<JoinHandle<()>> {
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
            permissions,
        } = attach;
        let (commands, receiver) = tokio::sync::mpsc::unbounded_channel();
        let input = LiveInput::new(child.stdin.take()?, Arc::new(AcpDialect { commands }));
        let (transport, ended, written) =
            transport::lines(input.clone(), child.stdout.take()?, log).ok()?;
        hub.register(request.claim.work_id.0, input.clone());
        let process = Process::of(child.id());
        let (resume, queue_notes) = external::attach_settings(self.provider, log, lang);
        transport::notice(log, "info", &permissions.table.note(lang));
        let session = client::Session {
            workspace: request.claim.workspace.clone(),
            native_id: request.claim.native_id.clone(),
            permissions: permissions.clone(),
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
    pub(super) fn session_id(&self, line: &str) -> Option<String> {
        let value: Value = serde_json::from_str(line).ok()?;
        if value.get("method").is_none() {
            return value["result"]["sessionId"].as_str().map(str::to_owned);
        }
        if value["method"] == "session/update" {
            return value["params"]["sessionId"].as_str().map(str::to_owned);
        }
        None
    }

    /// Whether the child's exit ended its work cleanly.
    pub(super) fn exited_clean(&self, live: bool, success: bool, observed: &Observed) -> bool {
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
