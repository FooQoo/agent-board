//! The execution layer runs what the scheduler decided. For each claim the scheduler hands it
//! through `ProviderAdapter`, `CliProviderAdapter` starts the provider's ACP adapter as a child
//! in its own process group, connects to it as an ACP client (`acp/`), keeps its live channel
//! (`live.rs`), writes the attempt's log (`output.rs`), and reports how the session ended. It
//! does not choose what runs, when, or how many: the scheduler does (`runtime::scheduler`).
//!
//! What a session can do inside its run is left to the provider's ACP session: the execution
//! layer opens or resumes the session, sends the turns, and answers the provider's permission
//! requests from the board's policy (`acp/policy.rs`, `claude_policy/`).

mod acp;
mod card_notes;
pub mod claude_policy;
mod codex_network;
mod driver;
mod idle;
mod live;
mod output;
mod providers;
mod secrets;
mod stop;
mod subagents;
mod worker;

use std::sync::Arc;

use tokio::sync::watch;

pub use card_notes::CardNotes;
pub use live::{LiveError, LiveHub};
pub use output::output_path;
pub use providers::ProviderCommand;
pub use secrets::hide_secrets;
pub use stop::stop_run;
pub use subagents::SUBAGENTS_MARKER;
pub use worker::CliProviderAdapter;

use crate::runtime::RuntimeHost;
// What the execution layer takes from the scheduler: the claim it runs, the contract of the
// adapter it implements (`runner`), and the provider the claim names.
use crate::runtime::SessionPhase;
use crate::runtime::scheduler::{Claim, ProcessIdentity, Provider, runner};

/// Runs the runtime worker inside `agboard serve`: the scheduler's loop
/// (`scheduler::spawn_sweeps`), with the server's adapter, which starts each claimed session
/// as a child of this server and writes its log under `log_dir`.
pub fn spawn_runtime_worker(
    runtime: Arc<RuntimeHost>,
    shared: std::path::PathBuf,
    log_dir: std::path::PathBuf,
    shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    let adapter = Arc::new(
        CliProviderAdapter::with_board(runtime.store.clone(), &shared, &log_dir)
            .with_live(runtime.live.clone()),
    );
    crate::runtime::scheduler::spawn_sweeps(runtime, shared, adapter, shutdown)
}
