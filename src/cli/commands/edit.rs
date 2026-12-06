use crate::business::store::validate::EpicId;
use crate::business::tasks::{EditTarget, EditText, TaskEdit};
use crate::cli::args::EditArgs;
use crate::cli::{Context, Outcome};
use crate::domain::Actor;
use crate::error::CliError;
use serde_json::json;

/// `edit`: the title, the text, the epic, and the planned version in one save, through the same
/// edit as the board's. The store makes every check before anything is written.
pub fn run(ctx: &mut Context, args: &EditArgs) -> Result<Outcome, CliError> {
    let mut stdin = std::io::stdin();
    let description = args.description.resolve(&mut stdin)?;
    let epic: Option<Option<EpicId>> = if args.clear_epic {
        Some(None)
    } else if let Some(raw) = &args.epic {
        Some(Some(EpicId::normalize(raw)?))
    } else {
        None
    };
    let plan = args.plan.choice()?;
    let project = ctx.project_id()?.clone();
    let result = ctx.files.edit_task_with(
        &project,
        args.id,
        TaskEdit {
            title: args.title.as_deref(),
            text: EditText::Whole(description.as_deref()),
            epic,
            plan,
            actor: Actor::Ai,
        },
        EditTarget::Card,
        ctx.clock.now(),
    )?;
    let mut task = result.value;
    crate::system::runs::state::view::put_on_task(ctx.files.shared_dir(), &project, &mut task);
    Ok(Outcome {
        changed: result.changed,
        human: format!("Updated #{}.\n", args.id),
        json: json!({"task": task}),
    })
}
