use crate::cli::args::AddArgs;
use crate::cli::{Context, Outcome};
use crate::domain::{Actor, NewTask};
use crate::error::CliError;
use crate::file_store::validate::EpicId;
use serde_json::json;

pub fn run(ctx: &mut Context, args: &AddArgs) -> Result<Outcome, CliError> {
    let mut stdin = std::io::stdin();
    let description = args.description.resolve(&mut stdin)?.unwrap_or_default();
    if args.actor.actor() == Actor::Ai {
        // The limits are checked first, so a text that is too long says so in any language.
        crate::domain::validate_title(&args.title)?;
        crate::domain::normalize_and_validate_description(
            &crate::file_store::frontmatter::parse(&description).body,
        )?;
        let shared = ctx.files.shared_dir();
        crate::content_language::ensure(shared, &[&args.title])?;
        crate::content_language::ensure_document(shared, [description.as_str()], None)?;
    }
    // The epic is checked before the task is written, so a wrong EPIC-ID creates nothing.
    let epic = args.epic.as_deref().map(EpicId::normalize).transpose()?;
    if let Some(id) = &epic {
        ctx.files.epic(ctx.project_id()?, id)?;
    }
    let project = ctx.project_id()?.clone();
    // The plan is resolved before the task is written, so a project with no release version
    // creates nothing.
    let plan = match args.plan.choice()? {
        Some(choice) => Some(ctx.files.resolve_version_choice(&project, &choice)?),
        None => None,
    };
    let new = NewTask {
        title: args.title.clone(),
        description,
        assignee: args.assignee.assignee(),
        actor: args.actor.actor(),
        draft: None,
    };
    let mut task = if args.backlog {
        ctx.files
            .create_task_in_backlog(&project, new, ctx.clock.now())?
    } else {
        ctx.files.create_task(&project, new, ctx.clock.now())?
    };
    if let Some(id) = &epic {
        task = ctx
            .files
            .set_task_epic(&project, task.id, Some(id), Actor::Ai, ctx.clock.now())?
            .value;
    }
    if let Some(choice) = &plan {
        task = ctx
            .files
            .set_task_planned_version(&project, task.id, choice, Actor::Ai, ctx.clock.now())?
            .value;
    }
    Ok(Outcome {
        changed: true,
        human: format!("Created #{} {}.\n", task.id, task.title),
        json: json!({"task": task}),
    })
}
