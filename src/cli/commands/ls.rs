use crate::business::store::model::TaskView;
use crate::business::store::reader::AllSnapshots;
use crate::cli::args::LsArgs;
use crate::cli::{Context, Outcome};
use crate::clock::format_utc;
use crate::{
    domain::{Column, VersionFilter},
    error::CliError,
};
use serde_json::json;

const COLUMNS: [Column; 4] = [Column::Backlog, Column::Todo, Column::Doing, Column::Done];

fn keep(args: &LsArgs, filter: Option<&VersionFilter>, task: &TaskView) -> bool {
    filter.is_none_or(|filter| filter.keeps(task.planned_version.as_deref()))
        && args.column.is_none_or(|c| task.task_status == c.column())
        && args
            .state
            .is_none_or(|s| task.agent_status == s.run_state())
        && (!args.awaiting_answer || task.awaiting_answer)
        && args.epic.as_deref().is_none_or(|epic| {
            task.epic_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(epic))
        })
}

pub fn run(ctx: &mut Context, args: &LsArgs) -> Result<Outcome, CliError> {
    if args.all_projects {
        return run_all_projects(ctx, args);
    }
    let project = ctx.project_id()?;
    let filter = args
        .version
        .resolve(|| Ok(ctx.files.project_versions(project)?.release))?;
    let tasks: Vec<TaskView> = crate::system::runs::state::view::board(&ctx.files, project)?
        .tasks
        .into_iter()
        .filter(|task| keep(args, filter.as_ref(), task))
        .collect();
    let text = crate::cli::output::ls_text(&tasks, &COLUMNS);
    Ok(Outcome {
        changed: false,
        human: text,
        json: json!({"tasks": super::usage::tasks_json(&ctx.files, project, &tasks)}),
    })
}

/// Every project's board from one read, with the filters applied to each
/// project's tasks. A project with no matching task stays, with no tasks.
fn run_all_projects(ctx: &mut Context, args: &LsArgs) -> Result<Outcome, CliError> {
    let filter = args.version.resolve(|| Ok(None))?;
    let fetched_at = format_utc(ctx.clock.now());
    let mut all = crate::system::runs::state::view::all_boards(&ctx.files)?;
    for project in &mut all.projects {
        project
            .tasks
            .retain(|task| keep(args, filter.as_ref(), task));
    }
    Ok(all_projects_outcome(ctx, &fetched_at, &all))
}

fn all_projects_outcome(ctx: &Context, fetched_at: &str, all: &AllSnapshots) -> Outcome {
    let mut projects = serde_json::to_value(&all.projects).unwrap_or_default();
    if let Some(items) = projects.as_array_mut() {
        for (item, project) in items.iter_mut().zip(&all.projects) {
            item["tasks"] =
                super::usage::tasks_json(&ctx.files, &project.project.id, &project.tasks);
        }
    }
    let human = if all.projects.is_empty() {
        super::project::NO_PROJECTS.to_string()
    } else {
        all.projects
            .iter()
            .map(|p| {
                format!(
                    "Project: {}\n{}",
                    p.project.name,
                    crate::cli::output::ls_text(&p.tasks, &COLUMNS)
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Outcome {
        changed: false,
        human,
        json: json!({
            "fetchedAt": fetched_at,
            "catalogVersion": all.catalog_version,
            "projects": projects,
        }),
    }
}
