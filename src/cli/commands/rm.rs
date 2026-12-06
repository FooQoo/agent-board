use crate::business::tasks::DeleteScope;
use crate::cli::args::RmArgs;
use crate::cli::{Context, Outcome};
use crate::{error::CliError, interact::confirm};
use serde_json::json;
use std::io::{BufRead, Write};

pub fn run(ctx: &mut Context, args: &RmArgs) -> Result<Outcome, CliError> {
    ctx.interactive |= confirm::is_interactive(ctx.json);
    run_with_io(
        ctx,
        args,
        &mut std::io::stdin().lock(),
        &mut std::io::stderr(),
    )
}

pub fn run_with_io(
    ctx: &Context,
    args: &RmArgs,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<Outcome, CliError> {
    let project_id = ctx.project_id()?;
    let task = crate::system::runs::state::view::task(&ctx.files, project_id, args.id)?;
    if ctx.json || !ctx.interactive {
        return Err(CliError::ConfirmationRequired {
            operation: "deleting a task".into(),
        });
    }
    if !confirm::confirm(
        &format!("Delete #{} {}? This cannot be undone.", task.id, task.title),
        input,
        output,
    )? {
        return Ok(Outcome {
            changed: false,
            human: "Cancelled. Nothing was changed.\n".into(),
            json: json!({"cancelled": true}),
        });
    }
    // A person confirmed above, so any task may go.
    ctx.files
        .delete_task(project_id, args.id, DeleteScope::Confirmed)?;
    Ok(Outcome {
        changed: true,
        human: format!("Deleted #{}.\n", args.id),
        json: json!({"deleted": args.id}),
    })
}
