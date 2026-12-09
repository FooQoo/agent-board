//! Arguments of `provider`: registering the external ACP providers of the provider registry.

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
#[command(
    after_help = "An external provider is any CLI that speaks the Agent Client Protocol over stdio. The registry is kept in agboard.db in the data directory; an agent runs with a registered provider when its tool is external:<id>.\n\nExamples:\n  agboard provider ls\n  agboard provider add -- example-agent acp\n  agboard provider add --id example --label \"Example Agent\" -- example-agent acp\n  agboard provider test example\n  agboard provider rm example"
)]
pub struct ProviderArgs {
    #[command(subcommand)]
    pub command: ProviderCommand,
}

#[derive(Subcommand, Debug)]
pub enum ProviderCommand {
    /// List the registered providers
    Ls,
    /// Register a provider: start the command, ask it who it is, and save it
    Add(ProviderAddArgs),
    /// Remove a provider from the registry
    Rm(ProviderRmArgs),
    /// Start a provider and print what it says about itself
    Test(ProviderTestArgs),
}

#[derive(Args, Debug)]
#[command(
    after_help = "The command is started once to read its ACP initialize answer; no session is opened and nobody is signed in. The id and the label come from the answer (agentInfo), else from the command's file name. A taken id gets a number (-2, -3).\n\nExamples:\n  agboard provider add -- example-agent acp\n  agboard provider add --id example --label \"Example Agent\" --env EXAMPLE_HOME=/tmp/x -- example-agent acp"
)]
pub struct ProviderAddArgs {
    /// The id (a-z, 0-9, -, _); given explicitly, it must be free
    #[arg(long, value_name = "ID")]
    pub id: Option<String>,
    /// The name shown in the settings screen
    #[arg(long, value_name = "LABEL")]
    pub label: Option<String>,
    /// How a session is reopened: resume, load, or none (default: what the provider advertises)
    #[arg(long, value_name = "MODE", value_parser = ["resume", "load", "none"])]
    pub resume: Option<String>,
    /// Do not run planning through this provider
    #[arg(long)]
    pub no_planning: bool,
    /// An environment variable for the command, as NAME=VALUE; repeatable
    #[arg(long, value_name = "NAME=VALUE")]
    pub env: Vec<String>,
    /// An extra argument with {workspace} and {writable_roots} expanded; repeatable, and a value
    /// that starts with a dash is given as --cwd-arg=--add-dir
    #[arg(long, value_name = "ARG")]
    pub cwd_arg: Vec<String>,
    /// The command to start and its arguments, after `--`
    #[arg(last = true, value_name = "COMMAND")]
    pub command: Vec<String>,
}

#[derive(Args, Debug)]
pub struct ProviderRmArgs {
    /// The id of the provider
    pub id: String,
}

#[derive(Args, Debug)]
pub struct ProviderTestArgs {
    /// The id of the provider
    pub id: String,
}
