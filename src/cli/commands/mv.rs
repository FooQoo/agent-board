use crate::cli::args::MvArgs;
use crate::cli::{Context, Outcome};
use crate::domain::Actor;
use crate::{domain::ChangeContext, error::CliError};
use serde_json::json;

pub fn run(ctx: &mut Context, args: &MvArgs) -> Result<Outcome, CliError> {
    let reason = args.change.resolve_reason()?;
    let actor = args.change.actor.actor();
    if actor == Actor::Ai {
        crate::content_language::ensure(ctx.files.shared_dir(), &[&reason])?;
    }
    let change = ChangeContext { actor, reason };
    let project_id = ctx.project_id()?;
    let to = args.column.column();
    let changed = ctx
        .files
        .move_work_task(project_id, args.id, to, change, ctx.clock.now())?;
    let human = if changed.changed {
        format!("Moved #{} to {}.\n", args.id, to.as_str())
    } else {
        format!("#{} is already in {}.\n", args.id, to.as_str())
    };
    Ok(Outcome {
        changed: changed.changed,
        human,
        json: json!({"task": changed.value}),
    })
}
