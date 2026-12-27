//! `inventory`: many task updates in one call, through the same operations as `mv`, `state`,
//! `edit`, and `history`. Every item is read and checked before the first write.

use std::io::Read;

use serde::Deserialize;
use serde_json::json;

use crate::business::tasks::{EditTarget, EditText, TaskEdit};
use crate::business::versions::VersionChoice;
use crate::cli::args::InventoryArgs;
use crate::cli::{Context, Outcome};
use crate::domain::{Actor, ChangeContext, Column, RunState, validate_version_name};
use crate::error::CliError;

/// One update. A field left out is not changed.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Item {
    pub id: i64,
    #[serde(default)]
    pub lane: Option<Column>,
    #[serde(default)]
    pub state: Option<RunState>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// `Some(None)` is an explicit null: remove the plan.
    #[serde(default, deserialize_with = "explicit")]
    pub planned_version: Option<Option<String>>,
    #[serde(default)]
    pub history: Option<String>,
}

fn explicit<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Wrapped { items: Vec<Item> },
    Bare(Vec<Item>),
}

fn invalid(reason: impl Into<String>) -> CliError {
    CliError::InvalidValue {
        field: "inventory".into(),
        reason: reason.into(),
    }
}

/// Reads the items from `path` ("-" for standard input).
pub(crate) fn read_items(path: &std::path::Path) -> Result<Vec<Item>, CliError> {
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
    let items = match serde_json::from_str::<Input>(&text) {
        Ok(Input::Wrapped { items } | Input::Bare(items)) => items,
        Err(e) => return Err(invalid(format!("the JSON is not a list of updates: {e}"))),
    };
    if items.is_empty() {
        return Err(invalid("the list of updates is empty"));
    }
    for item in &items {
        if let Some(Some(name)) = &item.planned_version {
            validate_version_name(name)?;
        }
    }
    Ok(items)
}

pub fn run(ctx: &mut Context, args: &InventoryArgs) -> Result<Outcome, CliError> {
    let items = read_items(&args.file)?;
    let actor = args.actor.actor();
    if actor == Actor::Ai {
        let texts: Vec<&str> = items
            .iter()
            .flat_map(|i| {
                [
                    i.title.as_deref(),
                    i.description.as_deref(),
                    i.history.as_deref(),
                ]
            })
            .flatten()
            .collect();
        crate::content_language::ensure(ctx.files.shared_dir(), &texts)?;
    }
    let project = ctx.project_id()?.clone();
    // Every task must exist before anything is written.
    let board = ctx.files.board(&project)?;
    if let Some(missing) = items
        .iter()
        .find(|i| !board.tasks.iter().any(|t| t.id == i.id))
    {
        return Err(CliError::TaskNotFound { id: missing.id });
    }
    let mut applied = Vec::new();
    let mut changed = false;
    for item in &items {
        match apply(ctx, &project, item, actor) {
            Ok(did) => {
                changed |= did;
                applied.push(item.id);
            }
            Err(error) => {
                return Err(CliError::InvalidValue {
                    field: "inventory".into(),
                    reason: format!(
                        "#{} was refused ({}); fully applied before it: {}",
                        item.id,
                        error.reason(),
                        list(&applied)
                    ),
                });
            }
        }
    }
    if let Some(data_dir) = ctx.files.shared_dir().parent() {
        crate::agent::inventory::taken(data_dir, &project, std::time::SystemTime::now());
    }
    Ok(Outcome {
        changed,
        human: format!("Took stock of {}.\n", list(&applied)),
        json: json!({"applied": applied, "changed": changed}),
    })
}

fn list(ids: &[i64]) -> String {
    if ids.is_empty() {
        return "nothing".into();
    }
    ids.iter()
        .map(|id| format!("#{id}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn apply(
    ctx: &mut Context,
    project: &crate::domain::ProjectId,
    item: &Item,
    actor: Actor,
) -> Result<bool, CliError> {
    let mut changed = false;
    let change = || ChangeContext {
        actor,
        reason: String::new(),
    };
    if item.title.is_some() || item.description.is_some() || item.planned_version.is_some() {
        let plan = item.planned_version.as_ref().map(|plan| match plan {
            Some(name) => VersionChoice::Named(name.clone()),
            None => VersionChoice::Unset,
        });
        changed |= ctx
            .files
            .edit_task_with(
                project,
                item.id,
                TaskEdit {
                    title: item.title.as_deref(),
                    text: EditText::Whole(item.description.as_deref()),
                    epic: None,
                    plan,
                    actor,
                },
                EditTarget::Card,
                ctx.clock.now(),
            )?
            .changed;
    }
    if let Some(note) = item.history.as_deref() {
        ctx.files
            .add_history(project, item.id, Some(note), ctx.clock.now())?;
        changed = true;
    }
    // A move sets the run state itself (idle), and a task in Done is read-only for agents, so
    // Done goes last and takes no run state; any other lane goes before the run state.
    let lane = item.lane.filter(|lane| *lane != Column::Done);
    if let Some(lane) = lane {
        changed |= ctx
            .files
            .move_work_task(project, item.id, lane, change(), ctx.clock.now())?
            .changed;
    }
    if let Some(state) = item.state.filter(|_| item.lane != Some(Column::Done)) {
        changed |= ctx
            .files
            .set_agent_status(project, item.id, state, change(), ctx.clock.now())?
            .changed;
    }
    if item.lane == Some(Column::Done) {
        changed |= ctx
            .files
            .move_work_task(project, item.id, Column::Done, change(), ctx.clock.now())?
            .changed;
    }
    Ok(changed)
}
