use std::io::Read;

use serde::Deserialize;
use serde_json::json;

use crate::business::store::validate::EpicId;
use crate::business::tasks::TaskCreate;
use crate::business::versions::VersionChoice;
use crate::cli::args::AddArgs;
use crate::cli::{Context, Outcome};
use crate::domain::{Actor, Assignee, Column, NewTask, validate_version_name};
use crate::error::CliError;

/// `add`: one save through the same create as the board's, with the epic and the planned
/// version set at once. The store makes every check before anything is written. With
/// `--batch`, many tasks already planned are created in order.
pub fn run(ctx: &mut Context, args: &AddArgs) -> Result<Outcome, CliError> {
    if let Some(path) = &args.batch {
        return batch(ctx, path, args.actor.actor());
    }
    let mut stdin = std::io::stdin();
    let description = args.description.resolve(&mut stdin)?.unwrap_or_default();
    let epic = args.epic.as_deref().map(EpicId::normalize).transpose()?;
    let plan = args.plan.choice()?;
    let task = create(
        ctx,
        Planned {
            title: args.title.clone().unwrap_or_default(),
            description,
            assignee: args
                .assignee
                .map_or(Assignee::Ai, |assignee| assignee.assignee()),
            epic: None,
            backlog: args.backlog,
            planned_version: None,
            release_version: false,
            acceptance: Vec::new(),
        },
        epic,
        plan,
        args.actor.actor(),
    )?;
    Ok(Outcome {
        changed: true,
        human: format!("Created #{} {}.\n", task.id, task.title),
        json: json!({"task": task}),
    })
}

/// One task of a batch. A field left out takes the default of `add`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Planned {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default = "ai")]
    assignee: Assignee,
    #[serde(default)]
    epic: Option<String>,
    #[serde(default)]
    backlog: bool,
    #[serde(default)]
    planned_version: Option<String>,
    #[serde(default)]
    release_version: bool,
    /// Acceptance conditions as plain sentences, written into the frontmatter as AC-1, AC-2, ...
    #[serde(default)]
    acceptance: Vec<String>,
}

/// The TASK.md text of `task`: its description, with the frontmatter of its acceptance
/// conditions in front when it lists any.
fn task_text(task: &Planned) -> Result<String, CliError> {
    if task.acceptance.is_empty() {
        return Ok(task.description.clone());
    }
    if task.description.trim_start().starts_with("---") {
        return Err(invalid(format!(
            "\"{}\" has both acceptance and a description with frontmatter; give the conditions in one place",
            task.title
        )));
    }
    let mut text = String::from("---\nacceptance:\n");
    for (index, condition) in task.acceptance.iter().enumerate() {
        let quoted = serde_json::to_string(condition.trim()).unwrap_or_default();
        text.push_str(&format!(
            "  - id: AC-{}\n    text: {quoted}\n    done: false\n",
            index + 1
        ));
    }
    text.push_str("---\n");
    text.push_str(&task.description);
    Ok(text)
}

fn ai() -> Assignee {
    Assignee::Ai
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Batch {
    Wrapped { tasks: Vec<Planned> },
    Bare(Vec<Planned>),
}

fn invalid(reason: impl Into<String>) -> CliError {
    CliError::InvalidValue {
        field: "batch".into(),
        reason: reason.into(),
    }
}

fn batch(ctx: &mut Context, path: &std::path::Path, actor: Actor) -> Result<Outcome, CliError> {
    let text = if path.as_os_str() == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| invalid(format!("standard input could not be read: {e}")))?;
        text
    } else {
        std::fs::read_to_string(path)
            .map_err(|e| invalid(format!("{} could not be read: {e}", path.display())))?
    };
    let tasks = match serde_json::from_str::<Batch>(&text) {
        Ok(Batch::Wrapped { tasks } | Batch::Bare(tasks)) => tasks,
        Err(e) => return Err(invalid(format!("the JSON is not a list of tasks: {e}"))),
    };
    if tasks.is_empty() {
        return Err(invalid("the list of tasks is empty"));
    }
    // Everything that can be checked without the board is checked before the first write.
    let mut prepared = Vec::with_capacity(tasks.len());
    for mut task in tasks {
        task.description = task_text(&task)?;
        if task.planned_version.is_some() && task.release_version {
            return Err(invalid(format!(
                "\"{}\" has both plannedVersion and releaseVersion",
                task.title
            )));
        }
        let epic = task.epic.as_deref().map(EpicId::normalize).transpose()?;
        let plan = match (&task.planned_version, task.release_version) {
            (Some(name), _) => Some(VersionChoice::Named(validate_version_name(name)?)),
            (None, true) => Some(VersionChoice::Release),
            (None, false) => None,
        };
        prepared.push((task, epic, plan));
    }
    if actor == Actor::Ai {
        let texts: Vec<&str> = prepared
            .iter()
            .flat_map(|(t, _, _)| [t.title.as_str(), t.description.as_str()])
            .collect();
        crate::content_language::ensure(ctx.files.shared_dir(), &texts)?;
    }
    let mut created = Vec::new();
    for (task, epic, plan) in prepared {
        let title = task.title.clone();
        match create(ctx, task, epic, plan, actor) {
            Ok(view) => created.push(view),
            Err(error) if created.is_empty() => return Err(error),
            Err(error) => {
                let ids: Vec<String> = created.iter().map(|t| format!("#{}", t.id)).collect();
                return Err(invalid(format!(
                    "\"{title}\" was refused ({}); created before it: {}",
                    error.reason(),
                    ids.join(", ")
                )));
            }
        }
    }
    let human = created
        .iter()
        .map(|t| format!("Created #{} {}.\n", t.id, t.title))
        .collect::<String>();
    Ok(Outcome {
        changed: true,
        human,
        json: json!({"tasks": created}),
    })
}

fn create(
    ctx: &mut Context,
    task: Planned,
    epic: Option<EpicId>,
    plan: Option<VersionChoice>,
    actor: Actor,
) -> Result<crate::business::store::model::TaskView, CliError> {
    let project = ctx.project_id()?.clone();
    ctx.files.create_task_with(
        &project,
        TaskCreate {
            task: NewTask {
                title: task.title,
                description: task.description,
                assignee: task.assignee,
                actor,
                draft: None,
            },
            lane: if task.backlog {
                Column::Backlog
            } else {
                Column::Todo
            },
            epic,
            plan,
        },
        ctx.clock.now(),
    )
}
