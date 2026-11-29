//! `orchestrate request`: file the request, then wait for the answer.

use std::io::Write;

use serde_json::{Value, json};

use super::{notify, started_by_board};
use crate::agent::message_wait::{MessageWaitEnd, wait_for_questions};
use crate::agent::orchestrator_identity as identity;
use crate::cli::args::OrchestrateRequestArgs;
use crate::cli::commands::message::{data_dir, ensure_serving};
use crate::cli::run::{fail, write_text};
use crate::cli::{Context, Env, output};
use crate::domain::{Actor, ProjectId};
use crate::error::CliError;
use crate::file_store::qa::{APPROVAL_LIFETIME_SECONDS, APPROVE, Question, REFUSED_BOARD_SESSION};

/// The exit code of a wait that ran out of time, or of a request that expired.
const EXIT_TIMEOUT: i32 = 5;
/// The exit code of a request that was withdrawn.
const EXIT_WITHDRAWN: i32 = 6;
/// The exit code of a request the user denied.
const EXIT_DENIED: i32 = 7;

/// One event line, as JSON or as a sentence.
fn event(out: &mut dyn Write, json: bool, value: Value, human: String) {
    let text = if json {
        output::render_json(&value)
    } else {
        human
    };
    write_text(out, &text);
}

/// File the request, refusing a session the board started. Returns the question and whether
/// this chat already had it open.
fn file(ctx: &Context) -> Result<(Question, bool), CliError> {
    let project = ctx.project_id()?.clone();
    let data = data_dir(ctx.files.shared_dir());
    let (who, ancestors) = identity::detect()?;
    let now = ctx.clock.now();
    if started_by_board(ctx, &project, &data, &ancestors)? {
        // The refusal is kept as a withdrawn request, and never shown.
        let secret = identity::new_secret()?;
        let approval = identity::approval_of(&who, &secret, Some(REFUSED_BOARD_SESSION));
        ctx.files
            .file_orchestrator_request(&project, approval, now)?;
        return Err(CliError::OrchestratorRefused {
            reason: REFUSED_BOARD_SESSION.into(),
        });
    }
    ctx.files.withdraw_expired_approvals(&project, now)?;
    let secret = identity::load_or_create_secret(&data, &who)?;
    let digest = identity::digest_of_secret(&secret);
    let approval = identity::approval_of(&who, &secret, None);
    let mut filed = ctx
        .files
        .file_orchestrator_request(&project, approval.clone(), now)?;
    // A request filed with a secret this chat no longer has could never connect it.
    let kept = filed
        .question
        .approval
        .as_ref()
        .map(|a| a.secret_digest.as_str());
    if filed.existing && kept != Some(digest.as_str()) {
        ctx.files
            .withdraw_message(&project, &filed.question.id, Actor::Ai, now)?;
        filed = ctx
            .files
            .file_orchestrator_request(&project, approval, now)?;
    }
    Ok((filed.question, filed.existing))
}

pub(super) fn run(ctx: &Context, env: &mut Env, args: &OrchestrateRequestArgs) -> i32 {
    let json = ctx.json;
    let prepared = (|| {
        if !args.no_wait {
            ensure_serving(ctx)?;
        }
        Ok::<_, CliError>((file(ctx)?, ctx.project_id()?.clone()))
    })();
    let ((question, resumed), project) = match prepared {
        Ok(found) => found,
        Err(error) => return fail(env, &error, json),
    };
    notify(ctx, env);
    let phrase = question
        .approval
        .as_ref()
        .map(|a| a.phrase.clone())
        .unwrap_or_default();
    let id = question.id.clone();
    let left = (APPROVAL_LIFETIME_SECONDS - (ctx.clock.now() - question.created_at).num_seconds())
        .max(1) as u64;
    let lead = if resumed {
        "Waiting again for"
    } else {
        "Asked the user to approve this chat as an orchestrator:"
    };
    event(
        &mut *env.stdout,
        json,
        json!({"type": "requested", "id": id, "phrase": phrase, "resumed": resumed, "expiresInSeconds": left}),
        format!(
            "{lead} {id}. Code: {phrase}. Ask the user to approve it on the board; it expires in {} minutes.",
            left.div_ceil(60)
        ),
    );
    if args.no_wait {
        return 0;
    }
    let timeout = args.timeout.unwrap_or(left).min(left);
    let ids = vec![id.clone()];
    let result = {
        let out: &mut dyn Write = &mut *env.stdout;
        wait_for_questions(
            ctx.files.shared_dir(),
            project.clone(),
            &ids,
            Some(timeout),
            args.heartbeat,
            |beat| {
                event(
                    &mut *out,
                    json,
                    json!({"type": "waiting", "id": id, "elapsed": beat.elapsed, "remaining": beat.remaining}),
                    format!("Waiting for the user to answer {id}."),
                );
            },
        )
    };
    match result {
        Ok(end) => finish(ctx, env, &project, &id, end, timeout == left),
        Err(error) => fail(env, &error, json),
    }
}

/// The last line of a wait, and its exit code. `whole` says the wait lasted the whole life of
/// the request, so a timeout is an expiry.
fn finish(
    ctx: &Context,
    env: &mut Env,
    project: &ProjectId,
    id: &str,
    end: MessageWaitEnd,
    whole: bool,
) -> i32 {
    let json = ctx.json;
    let (value, human, code) = match end {
        MessageWaitEnd::Answered(questions) => {
            let approved = questions
                .first()
                .and_then(|q| q.reply.as_ref())
                .and_then(|reply| reply.choice.as_deref())
                == Some(APPROVE);
            if approved {
                let data = data_dir(ctx.files.shared_dir());
                let connected = identity::detect()
                    .ok()
                    .and_then(|(who, _)| identity::load_secret(&data, &who))
                    .and_then(|secret| ctx.files.orchestrator_connection_of(project, &secret).ok())
                    .flatten()
                    .is_some();
                (
                    json!({"type": "approved", "id": id, "connected": connected}),
                    format!("The user approved {id}."),
                    0,
                )
            } else {
                (
                    json!({"type": "denied", "id": id}),
                    format!("The user denied {id}."),
                    EXIT_DENIED,
                )
            }
        }
        MessageWaitEnd::Withdrawn(_) => (
            json!({"type": "withdrawn", "id": id}),
            format!("{id} was withdrawn."),
            EXIT_WITHDRAWN,
        ),
        MessageWaitEnd::Timeout(_) if whole => {
            let _ = ctx
                .files
                .withdraw_message(project, id, Actor::Ai, ctx.clock.now());
            notify(ctx, env);
            (
                json!({"type": "expired", "id": id}),
                format!("{id} expired after 10 minutes. Ask again with orchestrate request."),
                EXIT_TIMEOUT,
            )
        }
        MessageWaitEnd::Timeout(_) => (
            json!({"type": "timeout", "id": id}),
            format!("Timed out. {id} stays open; wait again with orchestrate request."),
            EXIT_TIMEOUT,
        ),
    };
    event(&mut *env.stdout, json, value, human);
    code
}
