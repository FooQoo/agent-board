//! Our own ACP agents: `agboard acp codex` and `agboard acp claude`, hidden subcommands of the `agboard`
//! binary. Each speaks the Agent Client Protocol on its stdio, built on the
//! `agent-client-protocol` crate's agent side, and drives the provider's own CLI through the
//! interface that CLI already offers: `codex app-server --listen stdio://` (JSON-RPC) and
//! `claude -p --input-format stream-json --output-format stream-json` (JSON lines). There is
//! no Node, no external adapter, and no community package in between.
//!
//! The board starts them as child processes of itself (`std::env::current_exe()`, see
//! `execution::acp::own`) and talks to them with the one ACP client it has. They never decide
//! a permission: every approval request of the CLI is forwarded to the client as
//! `session/request_permission`, and the client's policy table answers it.
//!
//! One process serves one session. The code is split by who knows what: `server` is the ACP
//! connection, `actor` owns the session's child and its pending replies, `bridge` is the
//! child process, and each provider is a `Translator` (`codex`, `claude`) that knows only
//! its CLI's lines and ACP's messages, so it is tested against the lines the CLI printed.

mod actor;
mod bridge;
mod claude;
mod codex;
mod denied;
mod server;
mod stdio;
mod translate;
mod turn_end;

#[cfg(test)]
mod tests;

use std::ffi::OsString;

pub(crate) use self::claude::LAUNCH_VARIABLE as CLAUDE_LAUNCH;
pub(crate) use self::codex::FLAGS_VARIABLE as CODEX_FLAGS;
pub(crate) use self::server::{Adapter, serve};

/// Run `agboard acp <provider>` when `args` (the whole command line) ask for it; `None` for any
/// other command. It needs no data area: the agent never reads or writes the board. A CLI that
/// is not installed is not found here: opening the session fails with a message that names it,
/// which the board's client puts in the run log.
pub fn run_from_args(args: &[OsString]) -> Option<i32> {
    if args.get(1).is_none_or(|word| word != "acp") {
        return None;
    }
    let name = args.get(2).and_then(|word| word.to_str());
    let (adapter, program): (&'static Adapter, &str) = match name {
        Some("codex") => (&codex::ADAPTER, "codex"),
        Some("claude") => (&claude::ADAPTER, "claude"),
        _ => {
            eprintln!("usage: agboard acp <codex|claude>");
            return Some(2);
        }
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let result = runtime.map(|runtime| runtime.block_on(serve(adapter, stdio::stdio())));
    Some(match result {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => {
            eprintln!("agboard acp {program}: {error}");
            1
        }
        Err(error) => {
            eprintln!("agboard acp {program}: {error}");
            1
        }
    })
}

/// The agent of a provider, to serve in this process.
#[cfg(test)]
pub(crate) fn adapter(provider: crate::system::scheduler::Provider) -> Option<&'static Adapter> {
    use crate::system::scheduler::Provider;
    match provider {
        Provider::Codex => Some(&codex::ADAPTER),
        Provider::ClaudeCode => Some(&claude::ADAPTER),
        Provider::External(_) => None,
    }
}
