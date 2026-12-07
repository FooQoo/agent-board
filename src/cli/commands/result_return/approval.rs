//! Asking the user to approve one report to a protected card, waiting for the answer, and
//! writing the report with the approval.

use std::io::Write;

use serde_json::{Value, json};

use super::{notify, print};
use crate::agent::message_wait::{MessageWaitEnd, wait_for_questions};
use crate::agent::orchestrator_identity::{self as identity, Identity};
use crate::business::decisions::record::{
    APPROVAL_LIFETIME_SECONDS, APPROVE, ApprovalKind, MessageState, Question, ReportScope,
};
use crate::business::results::{ReturnGrant, ReturnInput};
use crate::cli::args::ResultReturnArgs;
use crate::cli::commands::message::{data_dir, ensure_serving};
use crate::cli::commands::orchestrate::started_by_board;
use crate::cli::commands::result::give_back;
use crate::cli::run::{fail, write_text};
use crate::cli::{Context, Env, output};
use crate::domain::{Actor, ProjectId};
use crate::error::CliError;

/// The exit code of a wait that ran out of time, or of a request that expired.
const EXIT_TIMEOUT: i32 = 5;
/// The exit code of a request that was withdrawn.
const EXIT_WITHDRAWN: i32 = 6;
/// The exit code of a request the user denied.
const EXIT_DENIED: i32 = 7;

fn refused(reason: &str) -> CliError {
    CliError::ReturnRefused {
        reason: reason.into(),
    }
}

/// One event line, as JSON or as a sentence.
fn event(out: &mut dyn Write, json: bool, value: Value, human: String) {
    let text = if json {
        output::render_json(&value)
    } else {
        human
    };
    write_text(out, &text);
}

/// What the chat brings to write with the approval `question`.
fn grant_of(question: &Question, who: &Identity, digest: &str) -> ReturnGrant {
    ReturnGrant {
        question_id: question.id.clone(),
        secret_digest: digest.to_string(),
        process_pid: who.pid,
        process_fingerprint: who.fingerprint.clone(),
        tool: who.tool.to_string(),
    }
}

/// Whether `question` is a request of this chat, with this secret, for this report. Whether the
/// report would be final is left out: the board decides it again at the write.
fn for_this_report(question: &Question, who: &Identity, digest: &str, scope: &ReportScope) -> bool {
    let Some(approval) = &question.approval else {
        return false;
    };
    let Some(report) = &approval.report else {
        return false;
    };
    approval.kind == ApprovalKind::ResultReturn
        && approval.process_pid == who.pid
        && approval.process_fingerprint == who.fingerprint
        && approval.tool == who.tool
        && approval.secret_digest == digest
        && report.task_id == scope.task_id
        && report.key == scope.key
        && report.summary == scope.summary
        && report.checked == scope.checked
        && report.link == scope.link
        && report.finish == scope.finish
}

/// Write the report with the approval `question`, and print the outcome with the approval's id.
fn write(
    ctx: &Context,
    env: &mut Env,
    args: &ResultReturnArgs,
    grant: &ReturnGrant,
) -> Result<i32, CliError> {
    let mut outcome = give_back(ctx, args, Some(grant))?;
    if let Some(object) = outcome.json.as_object_mut() {
        object.insert("approval".into(), json!(grant.question_id));
    }
    outcome.human.push_str(&format!(
        "Written with the user's approval {}.\n",
        grant.question_id
    ));
    Ok(print(ctx, env, outcome))
}

pub(super) fn run(ctx: &Context, env: &mut Env, args: &ResultReturnArgs) -> i32 {
    match ask(ctx, env, args) {
        Ok(code) => code,
        Err(error) => fail(env, &error, ctx.json),
    }
}

fn ask(ctx: &Context, env: &mut Env, args: &ResultReturnArgs) -> Result<i32, CliError> {
    let project = ctx.project_id()?.clone();
    let data = data_dir(ctx.files.shared_dir());
    let (who, ancestors) = identity::detect().map_err(|_| refused("no_session"))?;
    // A session the board started writes its own card only; it is never asked about.
    if started_by_board(&data, &ancestors)? {
        return Err(refused("board_session"));
    }
    let now = ctx.clock.now();
    let input = ReturnInput {
        summary: args.summary.clone(),
        checked: args.checked.clone(),
        link: args.link.clone(),
        key: args.key.clone(),
        finish: args.is_final,
    };
    let scope = ctx.files.return_scope(
        &project,
        args.task_id,
        &input,
        &crate::system::runs::state::overlay_tasks,
    )?;
    let secret = identity::load_or_create_secret(&data, &who)?;
    let digest = identity::digest_of_secret(&secret);
    let mine: Vec<Question> = ctx
        .files
        .approval_requests(&project)?
        .into_iter()
        .filter(|q| for_this_report(q, &who, &digest, &scope))
        .collect();
    // Asked again after the user approved: write with the approval that is still good.
    if let Some(approved) = mine.iter().rev().find(|q| {
        q.state() == MessageState::Closed
            && q.reply.as_ref().and_then(|r| r.choice.as_deref()) == Some(APPROVE)
    }) {
        match write(ctx, env, args, &grant_of(approved, &who, &digest)) {
            Err(CliError::ReturnRefused { reason }) if reason == "expired" => {}
            other => return other,
        }
    }
    if !args.no_wait {
        ensure_serving(ctx)?;
    }
    ctx.files.withdraw_expired_approvals(&project, now)?;
    let approval = identity::report_approval_of(&who, &secret, scope);
    let filed = match ctx.files.file_approval_request(&project, approval, now) {
        Err(CliError::OrchestratorRefused { reason }) => return Err(refused(&reason)),
        other => other?,
    };
    notify(ctx, env);
    let question = filed.question;
    let id = question.id.clone();
    let phrase = question
        .approval
        .as_ref()
        .map(|a| a.phrase.clone())
        .unwrap_or_default();
    let left =
        (APPROVAL_LIFETIME_SECONDS - (now - question.created_at).num_seconds()).max(1) as u64;
    let task = args.task_id;
    event(
        &mut *env.stdout,
        ctx.json,
        json!({"type": "approval_requested", "id": id, "taskId": task, "phrase": phrase, "resumed": filed.existing, "expiresInSeconds": left}),
        format!(
            "#{task} is protected. Asked the user to approve this one report: {id}. Code: {phrase}. Nothing is written until the user approves it on the board; it expires in {} minutes.",
            left.div_ceil(60)
        ),
    );
    if args.no_wait {
        return Ok(0);
    }
    let timeout = args.timeout.unwrap_or(left).min(left);
    let ids = vec![id.clone()];
    let end = {
        let out: &mut dyn Write = &mut *env.stdout;
        let json = ctx.json;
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
        )?
    };
    let asked = Asked {
        project: &project,
        id: &id,
        who: &who,
        digest: &digest,
    };
    finish(ctx, env, args, &asked, end, timeout == left)
}

/// The request the command waited for, and the chat that asked.
struct Asked<'a> {
    project: &'a ProjectId,
    id: &'a str,
    who: &'a Identity,
    digest: &'a str,
}

/// Write the report when the user approved it; otherwise say why nothing was written. `whole`
/// says the wait lasted the whole life of the request, so a timeout is an expiry.
fn finish(
    ctx: &Context,
    env: &mut Env,
    args: &ResultReturnArgs,
    asked: &Asked<'_>,
    end: MessageWaitEnd,
    whole: bool,
) -> Result<i32, CliError> {
    let json = ctx.json;
    let id = asked.id;
    let (value, human, code) = match end {
        MessageWaitEnd::Answered(questions) => {
            let Some(question) = questions.iter().find(|q| q.id == id) else {
                return Err(refused("not_approved"));
            };
            let choice = question.reply.as_ref().and_then(|r| r.choice.as_deref());
            if choice == Some(APPROVE) {
                return write(ctx, env, args, &grant_of(question, asked.who, asked.digest));
            }
            (
                json!({"type": "denied", "id": id}),
                format!("The user denied {id}. Nothing was written."),
                EXIT_DENIED,
            )
        }
        MessageWaitEnd::Withdrawn(_) => (
            json!({"type": "withdrawn", "id": id}),
            format!("{id} was withdrawn. Nothing was written."),
            EXIT_WITHDRAWN,
        ),
        MessageWaitEnd::Timeout(_) => {
            if whole {
                let _ = ctx
                    .files
                    .withdraw_message(asked.project, id, Actor::Ai, ctx.clock.now());
                notify(ctx, env);
                (
                    json!({"type": "expired", "id": id}),
                    format!(
                        "{id} expired after 10 minutes. Nothing was written; run the same command to ask again."
                    ),
                    EXIT_TIMEOUT,
                )
            } else {
                (
                    json!({"type": "timeout", "id": id}),
                    format!(
                        "Timed out. {id} stays open and nothing is written yet; run the same command to wait again."
                    ),
                    EXIT_TIMEOUT,
                )
            }
        }
    };
    event(&mut *env.stdout, json, value, human);
    Ok(code)
}
