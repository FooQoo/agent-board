//! `orchestrate`: the user's own chat asks to work the board as an orchestrator. The request
//! is an urgent question only the user answers; the command files it and waits like
//! `message wait` does. Nothing is typed anywhere: the chat is found from the processes above
//! the command (see `agent::orchestrator_identity`).

mod act;
mod request;
mod session;

use std::path::Path;

use serde_json::Value;

use super::message::data_dir;
use crate::agent::orchestrator_identity::Identity;
use crate::business::decisions::record::{Approval, Question};
use crate::cli::args::{Cli, OrchestrateArgs, OrchestrateCommand};
use crate::cli::run::{fail, write_text};
use crate::cli::{Context, Env, output};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::foundation::process::Ancestor;
use crate::system::store::RuntimeStore;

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
        action => return act::run(&ctx, env, action),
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

/// Whether the command runs in a session the board started: it carries a connection secret,
/// or one of its ancestors is the process of work the board has not released.
///
/// Check A fails closed: any non-empty `AGBOARD_CONNECTION_SECRET` refuses, whether or not it is
/// valid, revoked, expired, or foreign. It is never verified, so a broken secret cannot be a
/// way through.
///
/// Check B looks at every process between the command and the first process of the system, not
/// only the chat, against the work the board has not released. Known residual: a chat that
/// the board started and that detached itself (`setsid`, a double fork, or any reparenting
/// that drops the board's process from the chain) and that also dropped the secret from its
/// environment cannot be told from a chat the user opened. Ancestry cannot close that; the
/// refusal of a working folder is no answer either, since the user's own chat runs in the
/// same folder.
pub(crate) fn started_by_board(data: &Path, ancestors: &[Ancestor]) -> Result<bool, CliError> {
    if crate::business::store::session_secret::load_secret().is_some() {
        return Ok(true);
    }
    let database = data.join(crate::brand::DB_FILE);
    if !database.is_file() {
        return Ok(false);
    }
    let processes: Vec<(u32, String)> = ancestors
        .iter()
        .map(|a| (a.pid, a.fingerprint.clone()))
        .collect();
    RuntimeStore::open(&database)
        .and_then(|store| store.runs_any_work_of(&processes))
        .map_err(|error| CliError::DatabaseError {
            reason: error.to_string(),
        })
}

/// Whether `approval` was asked by this chat: the same process, told apart by its fingerprint,
/// and the same tool. The session ID of the environment is the chat's own word and decides
/// nothing.
fn asked_by(approval: &Approval, who: &Identity) -> bool {
    approval.kind == crate::business::decisions::record::ApprovalKind::Orchestrator
        && approval.process_pid == who.pid
        && approval.process_fingerprint == who.fingerprint
        && approval.tool == who.tool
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
