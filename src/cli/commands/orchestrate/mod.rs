//! `orchestrate`: the user's own chat asks to work the board as an orchestrator. The request
//! is an urgent question only the user answers; the command files it and waits like
//! `message wait` does. Nothing is typed anywhere: the chat is found from the processes above
//! the command (see `agent::orchestrator_identity`).

mod request;
mod session;

use std::path::Path;

use serde_json::Value;

use super::message::data_dir;
use crate::agent::orchestrator_identity::Identity;
use crate::cli::args::{Cli, OrchestrateArgs, OrchestrateCommand};
use crate::cli::run::{fail, write_text};
use crate::cli::{Context, Env, output};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::qa::{Approval, Question};
use crate::rap::RapStore;
use crate::rap::scheduler::process::Ancestor;

/// What a finished subcommand prints: the JSON, the text, and whether the board changed.
type Printed = (Value, String, bool);

pub fn execute(cli: &Cli, env: &mut Env, args: &OrchestrateArgs) -> i32 {
    let ctx = match crate::cli::run::prepare(cli, env) {
        Ok(ctx) => ctx,
        Err(error) => return fail(env, &error, cli.json),
    };
    let printed = match &args.command {
        OrchestrateCommand::Request(request) => return request::run(&ctx, env, request),
        OrchestrateCommand::Status => session::status(&ctx),
        OrchestrateCommand::End => session::end(&ctx),
    };
    match printed {
        Ok((value, human, changed)) => {
            let text = if ctx.json {
                output::render_json(&value)
            } else {
                human
            };
            write_text(env.stdout, &text);
            if changed {
                notify(&ctx, env);
            }
            0
        }
        Err(error) => fail(env, &error, cli.json),
    }
}

/// Tell a running server that the board changed.
fn notify(ctx: &Context, env: &mut Env) {
    let dir = data_dir(ctx.files.shared_dir());
    (env.after_commit)(ctx, &dir);
}

/// Whether the command runs in a session the board started: its secret is an active agent
/// connection, or one of its ancestors is the process of work the board has not released.
fn started_by_board(
    ctx: &Context,
    project: &ProjectId,
    data: &Path,
    ancestors: &[Ancestor],
) -> Result<bool, CliError> {
    if crate::agent::session_scope::session_scope(ctx.files.shared_dir(), project).is_some() {
        return Ok(true);
    }
    let database = data.join("rap.db");
    if !database.is_file() {
        return Ok(false);
    }
    let processes: Vec<(u32, String)> = ancestors
        .iter()
        .map(|a| (a.pid, a.fingerprint.clone()))
        .collect();
    RapStore::open(&database)
        .and_then(|store| store.runs_any_work_of(&processes))
        .map_err(|error| CliError::DatabaseError {
            reason: error.to_string(),
        })
}

/// Whether `approval` was asked by this chat.
fn asked_by(approval: &Approval, who: &Identity) -> bool {
    approval.session_key == who.session_key
        || (approval.process_pid == who.pid && approval.process_fingerprint == who.fingerprint)
}

/// The request of this chat that waits for an answer, if there is one.
fn open_request(
    ctx: &Context,
    project: &ProjectId,
    who: &Identity,
) -> Result<Option<Question>, CliError> {
    let now = ctx.clock.now();
    Ok(ctx
        .files
        .approval_requests(project)?
        .into_iter()
        .filter(|q| q.approval_pending(now))
        .find(|q| q.approval.as_ref().is_some_and(|a| asked_by(a, who))))
}
