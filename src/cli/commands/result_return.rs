//! `result return`: one result from work done off the board, written to an existing card.

use crate::cli::args::{Cli, ResultReturnArgs};
use crate::cli::commands::result::give_back;
use crate::cli::run::{fail, write_text};
use crate::cli::{Context, Env, Outcome, output};

pub fn execute(cli: &Cli, env: &mut Env, args: &ResultReturnArgs) -> i32 {
    let ctx = match crate::cli::run::prepare(cli, env) {
        Ok(ctx) => ctx,
        Err(error) => return fail(env, &error, cli.json),
    };
    match give_back(&ctx, args) {
        Ok(outcome) => print(&ctx, env, outcome),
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
    let dir = crate::paths::data_dir_of(ctx.files.shared_dir());
    (env.after_commit)(ctx, &dir);
}
