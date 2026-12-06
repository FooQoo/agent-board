//! `result ls|add`: the results delivered to the requester. Recording one is
//! a work note, so the lane and the run state stay as they are.

use std::fs;

use crate::business::results::ResultInput;
use crate::business::store::layout;
use crate::cli::args::{ResultAddArgs, ResultArgs, ResultCommand, ResultLsArgs};
use crate::cli::{Context, Outcome};
use crate::domain::{AttachmentInput, ResultKind};
use crate::error::{CliError, FileAction};
use serde_json::json;

pub fn run(ctx: &mut Context, args: &ResultArgs) -> Result<Outcome, CliError> {
    match &args.command {
        ResultCommand::Ls(args) => list(ctx, args),
        ResultCommand::Add(args) => add(ctx, args),
    }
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
