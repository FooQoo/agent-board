//! `epic assign`: give the open cards of an epic to another agent. A person's command.

use std::io::{BufRead, IsTerminal, Write};

use serde_json::json;

use crate::business::store::validate::EpicId;
use crate::business::store::{EpicAssignReport, EpicAssignState};
use crate::cli::args::EpicAssignArgs;
use crate::cli::{Context, Outcome};
use crate::error::CliError;
use crate::interact::confirm;

pub fn run(ctx: &mut Context, args: &EpicAssignArgs) -> Result<Outcome, CliError> {
    // Not `ctx.interactive`: that is false with --json, and a person can ask for JSON too. What
    // matters is that a person is at a terminal, because an agent has none.
    let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    run_with_io(
        ctx,
        args,
        terminal,
        &mut std::io::stdin().lock(),
        &mut std::io::stderr(),
    )
}

pub fn run_with_io(
    ctx: &Context,
    args: &EpicAssignArgs,
    terminal: bool,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<Outcome, CliError> {
    let project = ctx.project_id()?;
    let epic = EpicId::normalize(&args.id)?;
    let now = ctx.clock.now();
    // The preview reads only; it checks the epic and the agent before anything is asked.
    let mut preview = ctx.files.assign_epic_agent(
        project,
        &epic,
        &args.agent,
        true,
        &crate::system::runs::state::overlay_tasks,
        now,
    )?;
    if args.dry_run {
        return Ok(outcome(preview, false));
    }
    if !terminal {
        return Err(CliError::ConfirmationRequired {
            operation: "giving an epic's cards to another agent".into(),
        });
    }
    let moves = preview
        .tasks
        .iter()
        .filter(|t| t.state == EpicAssignState::Reassigned)
        .count();
    if moves == 0 {
        // Nothing would change, so nothing is asked and nothing is saved.
        preview.dry_run = false;
        return Ok(outcome(preview, false));
    }
    let _ = write!(output, "{}", human(&preview));
    if !confirm::confirm(
        &format!(
            "Give {moves} card(s) of epic {epic} to {}?",
            preview.agent.name
        ),
        input,
        output,
    )? {
        return Ok(Outcome {
            changed: false,
            human: "Cancelled. Nothing was changed.\n".into(),
            json: json!({"cancelled": true}),
        });
    }
    let report = ctx.files.assign_epic_agent(
        project,
        &epic,
        &args.agent,
        false,
        &crate::system::runs::state::overlay_tasks,
        now,
    )?;
    let changed = report
        .tasks
        .iter()
        .any(|t| t.state == EpicAssignState::Reassigned);
    Ok(outcome(report, changed))
}

fn outcome(report: EpicAssignReport, changed: bool) -> Outcome {
    Outcome {
        changed,
        human: human(&report),
        json: serde_json::to_value(&report).expect("the report serializes"),
    }
}

fn human(report: &EpicAssignReport) -> String {
    let mut text = format!(
        "Epic {} to {} ({}){}:\n",
        report.epic,
        report.agent.name,
        report.agent.id,
        if report.dry_run { ", dry run" } else { "" }
    );
    if report.tasks.is_empty() {
        text.push_str("  The epic has no cards.\n");
    }
    let name = |agent: &Option<crate::business::store::AgentRef>| {
        agent
            .as_ref()
            .map_or_else(|| "(none)".to_string(), |a| a.name.clone())
    };
    for task in &report.tasks {
        let verdict = match task.state {
            EpicAssignState::Reassigned if report.dry_run => "would change".to_string(),
            EpicAssignState::Reassigned => "reassigned".to_string(),
            EpicAssignState::Already => "already on this agent".to_string(),
            EpicAssignState::Skipped => format!(
                "skipped ({}: {})",
                task.code.as_deref().unwrap_or("unknown"),
                task.reason.as_deref().unwrap_or("")
            ),
        };
        text.push_str(&format!(
            "  #{}  {}  [{}]  {} -> {}  {}\n",
            task.id,
            task.title,
            task.task_status.as_str(),
            name(&task.from_agent),
            name(&task.to_agent),
            verdict
        ));
    }
    text
}
