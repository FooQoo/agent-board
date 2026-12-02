use crate::cli::args::{HistoryArgs, HistoryCommand, read_reason};
use crate::cli::{Context, Outcome};
use crate::error::CliError;
use serde_json::json;

pub fn run(ctx: &mut Context, args: &HistoryArgs) -> Result<Outcome, CliError> {
    let HistoryCommand::Add(args) = &args.command;
    let reason = read_reason(args.reason.as_deref(), args.reason_file.as_deref())?;
    if let Some(text) = reason.as_deref() {
        crate::content_language::ensure(ctx.files.shared_dir(), &[text])?;
    }
    let task = ctx.files.add_history(
        ctx.project_id()?,
        args.id,
        reason.as_deref(),
        ctx.clock.now(),
    )?;
    Ok(Outcome {
        changed: true,
        human: format!("Added history to #{}.\n", args.id),
        json: json!({"task": task}),
    })
}
