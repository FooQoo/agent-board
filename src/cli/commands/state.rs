//! `state`: a task's run state, idle, running, or paused. The board stores what the session
//! reports; it does not run the task or derive the state.

use serde_json::json;

use crate::cli::args::{StateArgs, read_reason};
use crate::cli::{Context, Outcome};
use crate::domain::{Actor, ChangeContext, validate_work_reason};
use crate::error::CliError;

pub fn run(ctx: &mut Context, args: &StateArgs) -> Result<Outcome, CliError> {
    let state = args.state.run_state();
    let actor = args.actor.actor();
    let reason = read_reason(args.reason.as_deref(), args.reason_file.as_deref())?
        .filter(|raw| !raw.trim().is_empty())
        .map(|raw| {
            validate_work_reason(&raw)?;
            Ok::<_, CliError>(raw)
        })
        .transpose()?
        .unwrap_or_default();
    if actor == Actor::Ai {
        crate::content_language::ensure(ctx.files.shared_dir(), &[&reason])?;
    }
    let project_id = ctx.project_id()?;
    let result = ctx.files.set_agent_status(
        project_id,
        args.id,
        state,
        ChangeContext { actor, reason },
        ctx.clock.now(),
    )?;
    let human = if result.changed {
        format!("#{} agent status is now {}.\n", args.id, state.as_str())
    } else {
        format!("#{} agent status is already {}.\n", args.id, state.as_str())
    };
    Ok(Outcome {
        changed: result.changed,
        human,
        json: json!({"task": result.value}),
    })
}
