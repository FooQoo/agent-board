//! `result return`: one result from work done off the board, written to an existing card.
//!
//! A card the session may write takes the report at once. A card it may not write (an agent's
//! card in Doing, written from a chat the user opened) is protected: the command asks the user
//! to approve this one report on the board, waits for the answer, and writes the report with
//! that approval only. The approval names the card, the words of the report, and the chat; the
//! board checks all of it again under the project lock right before it writes. It grants nothing
//! else: no other card, no run, stop, or change of agent, and no orchestrator connection.

mod approval;

use crate::cli::args::{Cli, ResultReturnArgs};
use crate::cli::commands::message::data_dir;
use crate::cli::commands::result::give_back;
use crate::cli::run::{fail, write_text};
use crate::cli::{Context, Env, Outcome, output};
use crate::error::CliError;

pub fn execute(cli: &Cli, env: &mut Env, args: &ResultReturnArgs) -> i32 {
    let ctx = match crate::cli::run::prepare(cli, env) {
        Ok(ctx) => ctx,
        Err(error) => return fail(env, &error, cli.json),
    };
    // A command line is a session, so its writes are checked against its connection.
    let _session = crate::business::store::enter_session_writes(
        crate::agent::connection_store::load_write_secret,
    );
    match give_back(&ctx, args, None) {
        Ok(outcome) => print(&ctx, env, outcome),
        // The card is protected from this session: ask the user for this one report.
        Err(CliError::NotConnected | CliError::NotAssignee { .. }) => {
            approval::run(&ctx, env, args)
        }
        Err(error) => fail(env, &error, ctx.json),
    }
}

/// Print the outcome of a return, and tell a running server when the board changed.
fn print(ctx: &Context, env: &mut Env, outcome: Outcome) -> i32 {
    let text = if ctx.json {
        output::render_json(&outcome.json)
    } else {
        outcome.human
    };
    write_text(env.stdout, &text);
    if outcome.changed {
        notify(ctx, env);
    }
    0
}

/// Tell a running server that the board changed.
fn notify(ctx: &Context, env: &mut Env) {
    let dir = data_dir(ctx.files.shared_dir());
    (env.after_commit)(ctx, &dir);
}
