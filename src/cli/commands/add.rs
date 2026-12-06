use crate::business::store::validate::EpicId;
use crate::business::tasks::TaskCreate;
use crate::cli::args::AddArgs;
use crate::cli::{Context, Outcome};
use crate::domain::{Column, NewTask};
use crate::error::CliError;
use serde_json::json;

/// `add`: one save through the same create as the board's, with the epic and the planned
/// version set at once. The store makes every check before anything is written.
pub fn run(ctx: &mut Context, args: &AddArgs) -> Result<Outcome, CliError> {
    let mut stdin = std::io::stdin();
    let description = args.description.resolve(&mut stdin)?.unwrap_or_default();
    let epic = args.epic.as_deref().map(EpicId::normalize).transpose()?;
    let plan = args.plan.choice()?;
    let project = ctx.project_id()?.clone();
    let task = ctx.files.create_task_with(
        &project,
        TaskCreate {
            task: NewTask {
                title: args.title.clone(),
                description,
                assignee: args.assignee.assignee(),
                actor: args.actor.actor(),
                draft: None,
            },
            lane: if args.backlog {
                Column::Backlog
            } else {
                Column::Todo
            },
            epic,
            plan,
        },
        ctx.clock.now(),
    )?;
    Ok(Outcome {
        changed: true,
        human: format!("Created #{} {}.\n", task.id, task.title),
        json: json!({"task": task}),
    })
}
