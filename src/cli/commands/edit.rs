use crate::cli::args::EditArgs;
use crate::cli::{Context, Outcome};
use crate::domain::Actor;
use crate::error::CliError;
use crate::file_store::validate::EpicId;
use serde_json::json;

pub fn run(ctx: &mut Context, args: &EditArgs) -> Result<Outcome, CliError> {
    let mut stdin = std::io::stdin();
    let description = args.description.resolve(&mut stdin)?;
    {
        let shared = ctx.files.shared_dir();
        // The limits are checked first, so a text that is too long says so in any language.
        if let Some(title) = &args.title {
            crate::domain::validate_title(title)?;
            crate::content_language::ensure(shared, &[title])?;
        }
        if let Some(text) = &description {
            crate::domain::normalize_and_validate_description(
                &crate::file_store::frontmatter::parse(text).body,
            )?;
            let previous = ctx
                .files
                .task(ctx.project_id()?, args.id)
                .ok()
                .map(|t| t.description);
            crate::content_language::ensure_document(shared, [text.as_str()], previous.as_deref())?;
        }
    }
    // The target epic is checked first, so a wrong EPIC-ID changes nothing.
    let epic: Option<Option<EpicId>> = if args.clear_epic {
        Some(None)
    } else if let Some(raw) = &args.epic {
        Some(Some(EpicId::normalize(raw)?))
    } else {
        None
    };
    let project = ctx.project_id()?.clone();
    if let Some(Some(id)) = &epic {
        ctx.files.epic(&project, id)?;
    }
    let plan = match args.plan.choice()? {
        Some(choice) => Some(ctx.files.resolve_version_choice(&project, &choice)?),
        None => None,
    };
    let mut changed = false;
    let mut task = None;
    if args.title.is_some() || description.is_some() {
        let result = ctx.files.edit_task(
            &project,
            args.id,
            args.title.as_deref(),
            description.as_deref(),
            ctx.clock.now(),
        )?;
        changed |= result.changed;
        task = Some(result.value);
    }
    if let Some(target) = &epic {
        let result = ctx.files.set_task_epic(
            &project,
            args.id,
            target.as_ref(),
            Actor::Ai,
            ctx.clock.now(),
        )?;
        changed |= result.changed;
        task = Some(result.value);
    }
    // The plan goes last: it is the one change a Done task accepts, so an edit that also
    // touches another field is refused before anything is saved.
    if let Some(choice) = &plan {
        let result = ctx.files.set_task_planned_version(
            &project,
            args.id,
            choice,
            Actor::Ai,
            ctx.clock.now(),
        )?;
        changed |= result.changed;
        task = Some(result.value);
    }
    let task = match task {
        Some(task) => task,
        None => crate::runtime::run_state::view::task(&ctx.files, &project, args.id)?,
    };
    Ok(Outcome {
        changed,
        human: format!("Updated #{}.\n", args.id),
        json: json!({"task": task}),
    })
}
