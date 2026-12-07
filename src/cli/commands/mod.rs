//! One module per subcommand. Each exposes
//! `pub fn run(ctx: &mut Context, args: &XxxArgs) -> Result<Outcome, CliError>`.

pub mod acceptance;
pub mod add;
pub mod agent;
pub mod attachment;
pub mod decision;
pub mod edit;
pub mod epic;
pub mod epic_assign;
pub mod epic_plan;
mod epic_text;
pub mod init;
pub(crate) mod local_http;
pub mod ls;
pub mod message;
pub mod mode;
pub mod mv;
pub mod open;
pub mod orchestrate;
pub mod progress;
pub mod project;
pub mod provider;
pub mod release;
pub mod remote;
pub mod result;
pub mod result_return;
pub mod rm;
pub mod serve;
pub mod serve_auto;
pub mod setup;
pub mod setup_remote;
mod setup_remote_ngrok;
mod setup_remote_tailscale;
pub mod show;
pub mod snapshot;
pub mod spec;
pub mod state;
pub mod stop;
mod usage;
pub mod version;
pub mod workspace;

pub mod history;
