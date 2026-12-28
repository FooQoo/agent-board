//! `agboard setup`: prepare the data directory and give the agents access to
//! the shared folder, by adding it to each agent's user settings.
//!
//! The plugin itself is installed with each agent's own plugin commands; setup
//! does not install, update, or trust it.
//!
//! A run has two phases. Everything is planned first without a change
//! ([`prepare`]): every settings file is read, validated and its new bytes
//! computed. Nothing is written if a settings file cannot be used. The plan is
//! then shown, and carried out after the user agrees ([`execute`]). A dry run
//! stops after the plan, so both share the same checks.

pub(crate) mod apply;
pub(crate) mod claude;
pub(crate) mod codex;
pub(crate) mod env;
mod execute;
pub(crate) mod plan;
mod prepare;
mod report;

pub use env::SetupEnv;
pub use execute::execute;
pub use prepare::{AgentPlan, Prepared, prepare};
pub use report::{AgentReport, FileReport, SetupReport, Status};

/// An agent setup works with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    Codex,
    Claude,
}

impl Agent {
    pub const ALL: [Agent; 2] = [Agent::Codex, Agent::Claude];

    /// The name used in `--agent` and in JSON output.
    pub fn key(self) -> &'static str {
        match self {
            Agent::Codex => "codex",
            Agent::Claude => "claude",
        }
    }

    /// The name used in human-readable output.
    pub fn label(self) -> &'static str {
        match self {
            Agent::Codex => "Codex",
            Agent::Claude => "Claude Code",
        }
    }
}

/// What a run was asked to do.
#[derive(Debug, Clone)]
pub struct SetupOptions {
    pub agents: Vec<Agent>,
    pub dry_run: bool,
}
