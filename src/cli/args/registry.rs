//! Arguments of `agent`.

use clap::{Args, Subcommand};

/// `agent` reads the registered agents.
#[derive(Args, Debug)]
pub struct AgentArgs {
    #[command(subcommand)]
    pub command: AgentCommand,
}

#[derive(Subcommand, Debug)]
pub enum AgentCommand {
    /// List the project's agents and which are connected
    Ls,
}
