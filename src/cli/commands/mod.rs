//! One module per subcommand. Each exposes
//! `pub fn run(ctx: &mut Context, args: &XxxArgs) -> Result<Outcome, CliError>`.

pub mod acceptance;
pub mod add;
pub mod attachment;
pub mod decision;
pub mod edit;
pub mod epic;
pub mod epic_plan;
mod epic_text;
pub mod init;
pub mod inventory;
pub mod ls;
pub mod mv;
pub mod open;
pub mod progress;
pub mod project;
pub mod release;
pub mod remote;
pub mod result;
pub mod result_return;
pub mod rm;
pub mod serve;
pub mod serve_auto;
pub mod setup;
pub mod setup_remote;
mod setup_remote_tailscale;
pub mod show;
pub mod snapshot;
pub mod spec;
pub mod state;
pub mod stop;
pub mod version;
pub mod workspace;

pub mod history;
