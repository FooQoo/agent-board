//! The Agent Client Protocol driver. Instead of a provider's own CLI, the board starts an ACP
//! adapter (`codex-acp`, `claude-agent-acp`) and talks to it as an ACP client over the child's
//! stdio, built on the `agent-client-protocol` crate. It serves live execution sessions and is
//! the default for a provider whose adapter has been checked (see `driver::select`): the
//! provider's own driver stays as the fallback when the adapter is missing or fails its
//! startup probe, and `RAP_DRIVER_CODEX` / `RAP_DRIVER_CLAUDE` force either one. Every other
//! launch keeps the provider's own driver.
//!
//! Finding the adapter. See `driver::locate`: the path in `RAP_ACP_CODEX_PATH` or
//! `RAP_ACP_CLAUDE_PATH`, else `codex-acp` or `claude-agent-acp` on `PATH`, else the
//! `adapters` folder of the data area. The release binaries of `claude-agent-acp` are
//! published on GitHub; `codex-acp` is published as an npm package
//! (`@agentclientprotocol/codex-acp`). The board does not depend on Node, so it never falls
//! back to `npx`. `codex-acp` runs the `codex` it bundles unless `CODEX_PATH` names another;
//! `claude-agent-acp` runs the `claude` named by `CLAUDE_CODE_EXECUTABLE`, else the one next
//! to it.
//!
//! Who owns what. The server owns the child's stdio, so a server restart ends the session
//! (stdin closes and the adapter exits at once, measured), and the usual recovery then
//! resumes it from the saved native id, which is the ACP session id and the provider's own
//! session id: the client sends `session/resume` (else `session/load`) with it. The raw
//! JSON-RPC of both directions is appended to the attempt's log (see `transport`); sessions
//! saved by the provider drivers keep their own logs and are read with their own parsers, the
//! log's first line says which is which.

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
mod probe;
mod said;
mod shell;
mod split;
mod steer;
mod told;
mod transport;

use std::sync::Arc;
use std::thread::JoinHandle;

use serde_json::Value;

use self::channel::AcpDialect;
use super::claude_policy;
use super::driver::{Attach, LaunchMode, LiveDriver};
use super::idle::{Process, close_when_idle};
use super::live::LiveInput;
use super::output::Observed;
use super::providers::{ProviderCommand, build_provider_command};
use super::runner::LaunchRequest;
use super::{Provider, SessionPhase, build_request_plan_command};
use crate::rap::worktree::sandbox::git_writable_roots;

pub(super) use external::{driver as external_driver, refusal as external_refusal};
pub(super) use own::program as own_program;
pub(super) use probe::probe;
pub(super) use transport::is_marker;

pub(super) static CLAUDE: AcpDriver = AcpDriver {
    provider: Provider::ClaudeCode,
    own: false,
};
pub(super) static CODEX: AcpDriver = AcpDriver {
    provider: Provider::Codex,
    own: false,
};
/// The same client with our own agent as the adapter (`RAP_DRIVER_<PROVIDER>=rap`, see `own`).
pub(super) static OWN_CLAUDE: AcpDriver = AcpDriver {
    provider: Provider::ClaudeCode,
    own: true,
};
pub(super) static OWN_CODEX: AcpDriver = AcpDriver {
    provider: Provider::Codex,
    own: true,
};

pub(super) struct AcpDriver {
    pub(super) provider: Provider,
    /// Whether the adapter is our own agent, the board's binary started again.
    pub(super) own: bool,
}

impl AcpDriver {
    /// The adapter to start: the one `locate` finds, else its default name (which then fails
    /// to start, with the name in the error).
    fn program(&self) -> String {
        if self.own {
            return own::program().map_or_else(
                || "rap".to_owned(),
                |path| path.to_string_lossy().into_owned(),
            );
        }
        let name = match self.provider {
            Provider::Codex => "codex-acp",
            Provider::ClaudeCode => "claude-agent-acp",
            Provider::External(_) => return String::new(),
        };
        super::driver::locate(self.provider).map_or_else(
            || name.to_owned(),
            |path| path.to_string_lossy().into_owned(),
        )
    }

    /// Whether the session runs inside an OS sandbox of the board's own making: our Codex agent
    /// in `workspace-write`, or our Claude agent when Claude Code's sandbox is available. Any
    /// other adapter, a planning session, and a Claude run that fell back to the allow-list are
    /// held to the table's allow-list instead.
    fn sandboxed(&self, request: &LaunchRequest) -> bool {
        if !self.own || request.claim.phase != SessionPhase::Execution {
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
    fn command(&self, request: &LaunchRequest, mode: &LaunchMode<'_>) -> ProviderCommand {
        // An external provider runs every launch over ACP, with the command it was registered with.
        if matches!(self.provider, Provider::External(_)) {
            return external::command(self.provider, request);
        }
        match mode {
            LaunchMode::Live => ProviderCommand {
                program: self.program(),
                args: if self.own {
                    own::args(self.provider)
                } else {
                    Vec::new()
                },
            },
            // The adapter drives live sessions only; the other launches are the provider's own.
            LaunchMode::OneShot { prompt } => build_provider_command(request, prompt),
            LaunchMode::RequestPlan { brief, data_dir } => build_request_plan_command(
                self.provider,
                request.claim.native_id.as_deref(),
                &request.claim.workspace,
                data_dir,
                brief,
            ),
        }
    }

    fn env(&self, request: &LaunchRequest) -> Vec<(String, String)> {
        if self.own {
            // The agent chooses the sandbox itself, from the mode and the workspace.
            return own::env(request.claim.phase);
        }
        match (self.provider, request.claim.phase) {
            (Provider::Codex, SessionPhase::Execution) => {
                let mut env = vec![("INITIAL_AGENT_MODE".into(), "workspace-write".into())];
                env.extend(codex_config(&request.claim.workspace));
                env
            }
            (Provider::Codex, SessionPhase::Planning) => {
                vec![("INITIAL_AGENT_MODE".into(), "read-only".into())]
            }
            (Provider::ClaudeCode, _) => Vec::new(),
            (Provider::External(_), _) => external::env(self.provider),
        }
    }

    fn owns_stdout(&self) -> bool {
        true
    }

    fn attach(&self, attach: Attach<'_>) -> Option<JoinHandle<()>> {
        let Attach {
            child,
            request,
            prompt,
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

    /// The client records turns itself, as it sends the prompts and reads their replies.
    fn track_turns(&self, _observed: &Observed, _line: &str) {}

    /// The client records the tools it denied itself, as it answers the requests.
    fn permission_denials(&self, _line: &str) -> Vec<String> {
        Vec::new()
    }

    /// The client records a usage limit itself, from the reply of the turn that hit it.
    fn rate_limit_until(&self, _line: &str, _fallback_until: i64) -> Option<i64> {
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

/// `CODEX_CONFIG` for a Codex run in `workspace`: a JSON object the adapter merges into the
/// session's Codex config. In a linked worktree the sandbox must also be allowed to write the
/// git folders the worktree keeps its index and objects in, or a commit fails; see
/// `worktree::sandbox`. A normal checkout needs none.
fn codex_config(workspace: &std::path::Path) -> Option<(String, String)> {
    let roots = git_writable_roots(workspace);
    if roots.is_empty() {
        return None;
    }
    let config = serde_json::json!({
        "sandbox_workspace_write": { "writable_roots": roots },
    });
    Some(("CODEX_CONFIG".into(), config.to_string()))
}

#[cfg(test)]
mod parity;
#[cfg(test)]
mod tests;
