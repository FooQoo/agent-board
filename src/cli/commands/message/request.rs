//! `message send` and `message accept`: a person's request, and an agent's receipt of a request
//! or of an answer.

use serde_json::json;

use super::{Printed, invalid};
use crate::business::decisions::{Accepted, RequestImage, SendRequestInput};
use crate::cli::Context;
use crate::cli::args::{MessageAcceptArgs, MessageAckArgs, MessageSendArgs, read_reason};
use crate::domain::Actor;
use crate::error::{CliError, FileAction};

fn read_image(path: &std::path::Path) -> Result<RequestImage, CliError> {
    let bytes = std::fs::read(path).map_err(|e| CliError::FileError {
        action: FileAction::Read,
        file: path.display().to_string(),
        reason: e.to_string(),
    })?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| invalid("send", "--image needs a file path."))?;
    Ok(RequestImage { name, bytes })
}

pub(super) fn send(ctx: &Context, args: &MessageSendArgs) -> Result<Printed, CliError> {
    if args.agent.is_some() && !args.plan {
        return Err(invalid("agent", "--agent needs --plan."));
    }
    let text = read_reason(args.text.as_deref(), args.text_file.as_deref())?
        .ok_or_else(|| invalid("send", "Give the request with --text or --text-file."))?;
    let images = args
        .images
        .iter()
        .map(|path| read_image(path))
        .collect::<Result<Vec<_>, _>>()?;
    if args.plan {
        return super::plan::send(ctx, &text, &images, args.agent.as_deref());
    }
    let request = ctx.files.send_request(
        ctx.project_id()?,
        SendRequestInput {
            text,
            images,
            target: args.task,
            agent_id: None,
        },
        ctx.clock.now(),
    )?;
    let mut human = format!("Sent request {}.\n", request.id);
    let mut json = json!({"request": request});
    // Untargeted requests stay open for an agent to pick up through progress.
    if args.task.is_none() {
        let warning = "This request will not be planned. Send it from the board or add --plan.";
        human.push_str(warning);
        human.push('\n');
        json["warning"] = json!(warning);
    }
    Ok(Printed {
        changed: true,
        human,
        json,
    })
}

pub(super) fn accept(ctx: &Context, args: &MessageAcceptArgs) -> Result<Printed, CliError> {
    let _session = crate::business::store::enter_session_writes(
        crate::agent::connection_store::load_write_secret,
    );
    let accepted =
        ctx.files
            .accept_message(ctx.project_id()?, &args.id, Actor::Ai, ctx.clock.now())?;
    Ok(match accepted {
        Accepted::Request(request) => Printed {
            changed: true,
            human: format!("Accepted request {}.\n", request.id),
            json: json!({"request": request}),
        },
        Accepted::Question(question) => Printed {
            changed: true,
            human: format!("Accepted the answer of {}.\n", question.id),
            json: json!({"question": question}),
        },
    })
}

pub(super) fn ack(ctx: &Context, args: &MessageAckArgs) -> Result<Printed, CliError> {
    let _session = crate::business::store::enter_session_writes(
        crate::agent::connection_store::load_write_secret,
    );
    let (request, changed) =
        ctx.files
            .acknowledge_note(ctx.project_id()?, &args.id, Actor::Ai, ctx.clock.now())?;
    Ok(Printed {
        changed,
        human: if changed {
            format!("Acknowledged note {}.\n", request.id)
        } else {
            format!("Note {} was already acknowledged.\n", request.id)
        },
        json: json!({"request": request, "changed": changed}),
    })
}
