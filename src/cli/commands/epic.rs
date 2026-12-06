//! `epic add|ls|show|edit|rm`: epics of the project named with `--project`.

use std::io::{BufRead, Write};

use serde_json::{Value, json};

use crate::cli::args::{
    EpicAddArgs, EpicArgs, EpicCommand, EpicEditArgs, EpicIdArgs, EpicSendArgs,
};
use crate::cli::{Context, Outcome};
use crate::domain::{Draft, is_open_ended_epic};
use crate::error::CliError;
use crate::file_store::model::{EpicUpdate, EpicView, NewEpic};
use crate::file_store::reader::ProjectSnapshot;
use crate::file_store::validate::EpicId;
use crate::interact::confirm;

pub fn run(ctx: &mut Context, args: &EpicArgs) -> Result<Outcome, CliError> {
    match &args.command {
        EpicCommand::Add(args) => add(ctx, args),
        EpicCommand::Ls => ls(ctx),
        EpicCommand::Show(args) => show(ctx, args),
        EpicCommand::Edit(args) => edit(ctx, args),
        EpicCommand::Send(args) => send(ctx, args),
        EpicCommand::Plan(args) => super::epic_plan::run(ctx, args),
        EpicCommand::Assign(args) => super::epic_assign::run(ctx, args),
        EpicCommand::Rm(args) => {
            ctx.interactive |= confirm::is_interactive(ctx.json);
            rm_with_io(
                ctx,
                args,
                &mut std::io::stdin().lock(),
                &mut std::io::stderr(),
            )
        }
    }
}

fn add(ctx: &mut Context, args: &EpicAddArgs) -> Result<Outcome, CliError> {
    // Epics keep no history; the command line requires the actor.
    super::epic_text::check_add(ctx, args)?;
    let epic = ctx.files.create_epic(
        ctx.project_id()?,
        NewEpic {
            id: args.id.clone(),
            name: args.name.clone(),
            color: args.color.clone(),
            draft: None,
            document: None,
        },
        ctx.clock.now(),
    )?;
    Ok(Outcome {
        changed: true,
        human: format!("Created epic {} {}.\n", epic.id, epic.name),
        json: json!({"epic": epic}),
    })
}

/// The JSON of an epic in a list: its metadata and how many tasks name it,
/// archived ones included, as the delete rule counts them.
fn summary(epic: &EpicView, task_count: usize) -> Value {
    let mut value = serde_json::to_value(epic).expect("epics serialize");
    if let Value::Object(map) = &mut value {
        map.remove("document");
        map.insert("taskCount".into(), json!(task_count));
    }
    value
}

/// How many tasks of the snapshot name each epic, by EPIC-ID.
fn task_count(snapshot: &ProjectSnapshot, epic: &str) -> usize {
    snapshot
        .tasks
        .iter()
        .filter(|task| task.epic_id.as_deref() == Some(epic))
        .count()
}

fn ls(ctx: &mut Context) -> Result<Outcome, CliError> {
    let snapshot = ctx.files.snapshot(ctx.project_id()?)?;
    let mut epics = snapshot.epics.clone();
    epics.sort_by(|a, b| a.id.cmp(&b.id));
    if epics.is_empty() {
        return Ok(Outcome {
            changed: false,
            human: "No epics.\n".into(),
            json: json!({"epics": []}),
        });
    }
    let mut human = String::new();
    let mut listed = Vec::new();
    for epic in &epics {
        let count = task_count(&snapshot, epic.id.as_str());
        human.push_str(&format!(
            "{}  {}  {}{}  tasks: {}\n",
            epic.id,
            epic.name,
            epic.color,
            draft_label(epic.draft),
            count
        ));
        listed.push(summary(epic, count));
    }
    Ok(Outcome {
        changed: false,
        human,
        json: json!({"epics": listed}),
    })
}

fn show(ctx: &mut Context, args: &EpicIdArgs) -> Result<Outcome, CliError> {
    let id = EpicId::normalize(&args.id)?;
    let project = ctx.project_id()?;
    let epic = ctx.files.epic(project, &id)?;
    let tasks = task_count(&ctx.files.snapshot(project)?, id.as_str());
    let mut human = format!(
        "{}  {}\nColor: {}\nDraft: {}\nTasks: {}\n\n{}",
        epic.id,
        epic.name,
        epic.color,
        draft_name(epic.draft),
        tasks,
        epic.document
    );
    if !human.ends_with('\n') {
        human.push('\n');
    }
    Ok(Outcome {
        changed: false,
        human,
        json: json!({"epic": epic}),
    })
}

fn edit(ctx: &mut Context, args: &EpicEditArgs) -> Result<Outcome, CliError> {
    let id = EpicId::normalize(&args.id)?;
    let mut stdin = std::io::stdin();
    let document = args.document.resolve(&mut stdin)?;
    let project = ctx.project_id()?;
    super::epic_text::check_edit(ctx, &id, args, document.as_deref())?;
    let mut changed = false;
    let mut epic = None;
    if args.name.is_some() || args.color.is_some() || document.is_some() {
        let result = ctx.files.update_epic(
            project,
            &id,
            EpicUpdate {
                name: args.name.clone(),
                color: args.color.clone(),
                draft: None,
                document,
                refuse_if_draft: true,
            },
            ctx.clock.now(),
        )?;
        changed |= result.changed;
        epic = Some(result.value);
    }
    if let Some(values) = &args.waves {
        let waves = super::epic_text::parse_waves(values)?;
        let result = ctx
            .files
            .set_epic_waves(project, &id, &waves, true, ctx.clock.now())?;
        changed |= result.changed;
        epic = Some(result.value);
    }
    let epic = match epic {
        Some(epic) => epic,
        None => ctx.files.epic(project, &id)?,
    };
    let human = if changed {
        format!("Updated epic {id}.\n")
    } else {
        format!("Epic {id} is unchanged.\n")
    };
    Ok(Outcome {
        changed,
        human,
        json: json!({"epic": epic}),
    })
}

/// Delete an epic after a person confirms it at a terminal. The epic must
/// exist and not be BUG or ENHANCEMENT (`epic_open_ended`), and the store
/// refuses it while a task names it (`epic_in_use`).
pub fn rm_with_io(
    ctx: &Context,
    args: &EpicIdArgs,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<Outcome, CliError> {
    let id = EpicId::normalize(&args.id)?;
    let project = ctx.project_id()?;
    ctx.files.epic(project, &id)?;
    if is_open_ended_epic(id.as_str()) {
        return Err(CliError::EpicOpenEnded { id: id.to_string() });
    }
    if ctx.json || !ctx.interactive {
        return Err(CliError::ConfirmationRequired {
            operation: "deleting an epic".into(),
        });
    }
    if !confirm::confirm(
        &format!("Delete epic {id}? This cannot be undone."),
        input,
        output,
    )? {
        return Ok(Outcome {
            changed: false,
            human: "Cancelled. Nothing was changed.\n".into(),
            json: json!({"cancelled": true}),
        });
    }
    ctx.files.delete_epic(project, &id)?;
    // The epic's run goes with it, as when the screen deletes it. The epic is gone already, so
    // a failure here does not fail the command: the run-state sweep lets go of the run too.
    if let Err(error) = crate::runtime::release_deleted_epic_run(
        ctx.files.shared_dir(),
        project.as_str(),
        id.as_str(),
    ) {
        eprintln!("The run of epic {id} is let go of later: {error}");
    }
    Ok(Outcome {
        changed: true,
        human: format!("Deleted epic {id}.\n"),
        json: json!({"deleted": id.to_string()}),
    })
}

fn draft_label(draft: Option<Draft>) -> &'static str {
    match draft {
        None => "",
        Some(Draft::Human) => " [draft]",
    }
}

fn draft_name(draft: Option<Draft>) -> &'static str {
    match draft {
        None => "no",
        Some(Draft::Human) => "human",
    }
}

fn send(ctx: &mut Context, args: &EpicSendArgs) -> Result<Outcome, CliError> {
    let id = EpicId::normalize(&args.id)?;
    let project = ctx.project_id()?;
    let actor = args.actor.actor();
    let ack = super::mv::ack_of(actor, args.force)?;
    let only = args
        .tasks
        .as_deref()
        .map(super::epic_text::parse_task_ids)
        .transpose()?;
    let reason =
        crate::cli::args::read_reason(args.reason.as_deref(), args.reason_file.as_deref())?
            .unwrap_or_default();
    if !reason.trim().is_empty() {
        crate::domain::validate_work_reason(&reason)?;
        super::epic_text::check_reason(ctx, actor, &reason)?;
    }
    let result = ctx.files.send_epic(
        project,
        &id,
        only.as_deref(),
        actor,
        ack,
        reason.trim(),
        ctx.clock.now(),
    )?;
    let sent = &result.value.sent;
    let human = if result.changed {
        format!("Sent {} task(s) of epic {} to Todo.\n", sent.len(), id)
    } else {
        format!("Epic {id} has nothing to send.\n")
    };
    Ok(Outcome {
        changed: result.changed,
        human,
        json: json!({"epic": result.value.epic, "sent": sent}),
    })
}
