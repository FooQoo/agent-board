//! `result ls|add`: the results delivered to the requester. Recording one is
//! a work note, so the lane and the run state stay as they are.

use std::fs;

use crate::business::results::{ResultInput, ReturnGrant, ReturnInput};
use crate::business::store::layout;
use crate::cli::args::{ResultAddArgs, ResultArgs, ResultCommand, ResultLsArgs, ResultReturnArgs};
use crate::cli::{Context, Outcome};
use crate::domain::{AttachmentInput, ResultKind};
use crate::error::{CliError, FileAction};
use serde_json::json;

pub fn run(ctx: &mut Context, args: &ResultArgs) -> Result<Outcome, CliError> {
    match &args.command {
        ResultCommand::Ls(args) => list(ctx, args),
        ResultCommand::Add(args) => add(ctx, args),
        ResultCommand::Return(args) => give_back(ctx, args, None),
    }
}

/// `result return`: one result from work done off the board. `grant` is the user's approval
/// of this one report, for a task the session may not write.
pub(crate) fn give_back(
    ctx: &Context,
    args: &ResultReturnArgs,
    grant: Option<&ReturnGrant>,
) -> Result<Outcome, CliError> {
    let texts: Vec<&str> = [Some(args.summary.as_str()), args.checked.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    crate::content_language::ensure(ctx.files.shared_dir(), &texts)?;
    let returned = ctx.files.return_result(
        ctx.project_id()?,
        args.task_id,
        ReturnInput {
            summary: args.summary.clone(),
            checked: args.checked.clone(),
            link: args.link.clone(),
            key: args.key.clone(),
            finish: args.is_final,
        },
        grant,
        &crate::system::runs::state::overlay_tasks,
        ctx.clock.now(),
    )?;
    let result = &returned.result;
    let id = args.task_id;
    let title = &returned.task.title;
    let mut human = if returned.created {
        format!(
            "Returned {} result v{} to #{id} {title}.\n",
            result.kind.as_str(),
            result.version
        )
    } else {
        format!(
            "Result v{} was already returned to #{id} {title}; nothing changed.\n",
            result.version
        )
    };
    if !returned.report_only.is_empty() {
        let codes: Vec<&str> = returned.report_only.iter().map(|r| r.code()).collect();
        human.push_str(&format!(
            "Recorded as a report only: {}.\n",
            codes.join(", ")
        ));
    }
    human.push_str(if returned.done {
        "The task is Done.\n"
    } else {
        "The task is not Done.\n"
    });
    let outcome = match result.kind {
        ResultKind::Final => "final",
        ResultKind::Progress => "report",
    };
    Ok(Outcome {
        changed: returned.created,
        human,
        json: json!({
            "taskId": id,
            "title": title,
            "outcome": outcome,
            "result": result,
            "created": returned.created,
            "reportOnly": returned.report_only.iter().map(|r| r.code()).collect::<Vec<_>>(),
            "done": returned.done,
            "taskStatus": returned.task.task_status,
        }),
    })
}

fn list(ctx: &mut Context, args: &ResultLsArgs) -> Result<Outcome, CliError> {
    let results =
        crate::system::runs::state::view::task(&ctx.files, ctx.project_id()?, args.task_id)?
            .results;
    let human = if results.is_empty() {
        format!("#{} has no results.\n", args.task_id)
    } else {
        results
            .iter()
            .map(|r| {
                format!(
                    "v{} {} {} {}\n",
                    r.version,
                    r.kind.as_str(),
                    crate::clock::format_utc(r.at),
                    r.title
                )
            })
            .collect()
    };
    Ok(Outcome {
        changed: false,
        human,
        json: json!({"taskId": args.task_id, "results": results}),
    })
}

fn add(ctx: &mut Context, args: &ResultAddArgs) -> Result<Outcome, CliError> {
    if args.actor.actor() == crate::domain::Actor::Ai {
        let texts: Vec<&str> = [args.title.as_deref(), args.summary.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        crate::content_language::ensure(ctx.files.shared_dir(), &texts)?;
    }
    let mut images = Vec::new();
    for path in &args.file {
        let bytes = fs::read(path).map_err(|e| CliError::FileError {
            action: FileAction::Read,
            file: path.display().to_string(),
            reason: e.to_string(),
        })?;
        images.push(AttachmentInput {
            id: crate::business::store::io::random_hex(16).map_err(|e| CliError::FileError {
                action: FileAction::Write,
                file: "attachment".into(),
                reason: e.to_string(),
            })?,
            name: path
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .to_owned(),
            bytes,
        });
    }
    let recorded = ctx.files.add_result(
        ctx.project_id()?,
        args.task_id,
        ResultInput {
            kind: if args.is_final {
                ResultKind::Final
            } else {
                ResultKind::Progress
            },
            title: args.title.clone(),
            summary: args.summary.clone().unwrap_or_default(),
            plan: args.plan.clone(),
            link: args.link.clone(),
            images,
            key: args.key.clone(),
            published: args.published.clone(),
        },
        ctx.clock.now(),
    )?;
    let result = &recorded.result;
    let paths: Vec<String> = recorded
        .attachments
        .iter()
        .map(|a| {
            let ext = layout::asset_extension(&a.media_type).unwrap_or("png");
            format!("assets/{}.{ext}", a.id)
        })
        .collect();
    let human = if recorded.created {
        let plan = result
            .plan_id
            .as_deref()
            .map(|p| format!(" for plan {p}"))
            .unwrap_or_default();
        format!(
            "Recorded {} result v{}{plan} on #{}.\n",
            result.kind.as_str(),
            result.version,
            args.task_id
        )
    } else {
        format!(
            "Result v{} was already recorded on #{}; nothing changed.\n",
            result.version, args.task_id
        )
    };
    let mut human = human;
    if result.kind == ResultKind::Final && !recorded.remaining_plans.is_empty() {
        let ids: Vec<&str> = recorded
            .remaining_plans
            .iter()
            .map(|plan| plan.id.as_str())
            .collect();
        human.push_str(&format!(
            "The task completes when every planned result is delivered. Still to deliver: {}.\n",
            ids.join(", ")
        ));
    }
    Ok(Outcome {
        changed: recorded.created,
        human,
        json: json!({
            "taskId": args.task_id,
            "result": result,
            "created": recorded.created,
            "remainingPlans": recorded.remaining_plans,
            "attachment": recorded.attachments.first(),
            "path": paths.first(),
            "attachments": recorded.attachments,
            "paths": paths,
        }),
    })
}
