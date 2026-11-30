//! The actions of an approved orchestrator: run, stop, delete, assign, series, and send. Each is
//! one call to the board's own route, so the same checks decide it as for a click on the screen.
//! The chat is found from the processes above the command; its secret is the private file the
//! board approved. The route accepts it only on its own table (`orchestrator_scope`).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{Value, json};

use super::started_by_board;
use crate::agent::orchestrator_identity as identity;
use crate::cli::args::{OrchestrateCommand, SeriesAction};
use crate::cli::commands::message::{data_dir, ensure_serving};
use crate::cli::run::{fail, write_text};
use crate::cli::{Context, Env, output};
use crate::error::CliError;
use crate::file_store::qa::REFUSED_BOARD_SESSION;

/// How long one call may take; starting a run can wait for the scheduler.
const CALL_TIMEOUT: Duration = Duration::from_secs(90);

/// The method, path, and JSON body of the board route an action is.
fn route(project: &str, command: &OrchestrateCommand) -> (&'static str, String, Value) {
    let base = format!("/api/projects/{project}");
    match command {
        OrchestrateCommand::Run(a) => ("POST", format!("{base}/tasks/{}/run", a.task), json!({})),
        OrchestrateCommand::Stop(a) => (
            "POST",
            format!("{base}/tasks/{}/run/stop", a.task),
            json!({}),
        ),
        OrchestrateCommand::Rm(a) => ("DELETE", format!("{base}/tasks/{}", a.task), json!({})),
        OrchestrateCommand::Assign(a) => (
            "PUT",
            format!("{base}/tasks/{}/agent", a.task),
            json!({"agentId": a.agent}),
        ),
        OrchestrateCommand::Series(a) => {
            let action = match a.action {
                SeriesAction::Start => "start",
                SeriesAction::Stop => "stop",
            };
            (
                "POST",
                format!("{base}/epics/{}/series/{action}", a.epic),
                json!({}),
            )
        }
        OrchestrateCommand::Send(a) => match (&a.epic, a.task) {
            (Some(epic), _) => (
                "POST",
                format!("{base}/epics/{epic}/send"),
                json!({"ack": a.ack}),
            ),
            (None, task) => (
                "POST",
                format!("{base}/tasks/{}/send", task.unwrap_or_default()),
                json!({"ack": a.ack}),
            ),
        },
        // The other subcommands are not actions.
        _ => ("GET", String::new(), json!({})),
    }
}

/// One HTTP/1.1 call to the local board. The reply is read to the end of the connection.
fn call(
    port: u16,
    method: &str,
    path: &str,
    secret: &str,
    body: &Value,
) -> std::io::Result<(u16, String)> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
    stream.set_read_timeout(Some(CALL_TIMEOUT))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let text = body.to_string();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Rap-Orchestrator: {secret}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    stream.write_all(request.as_bytes())?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw)?;
    let reply = String::from_utf8_lossy(&raw).into_owned();
    let (head, rest) = reply.split_once("\r\n\r\n").unwrap_or((&reply, ""));
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let chunked = head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    Ok((
        status,
        if chunked {
            unchunk(rest)
        } else {
            rest.to_string()
        },
    ))
}

/// The body of a chunked reply.
fn unchunk(mut rest: &str) -> String {
    let mut out = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let Ok(n) = usize::from_str_radix(size.trim(), 16) else {
            break;
        };
        if n == 0 || after.len() < n {
            break;
        }
        out.push_str(&after[..n]);
        rest = after[n..].trim_start_matches("\r\n");
    }
    out
}

/// What the action needs before it calls: the project, this chat's secret, and the port.
fn prepare(ctx: &Context) -> Result<(String, String, u16), CliError> {
    let project = ctx.project_id()?.to_string();
    let data = data_dir(ctx.files.shared_dir());
    let (who, ancestors) = identity::detect()?;
    // A session the board started works as its card's agent and never as an orchestrator.
    if started_by_board(&data, &ancestors)? {
        return Err(CliError::OrchestratorRefused {
            reason: REFUSED_BOARD_SESSION.into(),
        });
    }
    let secret = identity::load_secret(&data, &who).ok_or(CliError::NotConnected)?;
    // The board refuses the call anyway; this says why before it is made.
    if ctx
        .files
        .orchestrator_connection_of(ctx.project_id()?, &secret)?
        .is_none()
    {
        return Err(CliError::NotConnected);
    }
    ensure_serving(ctx)?;
    let port = crate::paths::read_serve_info_in(&data)
        .map(|info| info.port)
        .ok_or_else(|| CliError::BoardUnavailable {
            reason: "No running server was found. Run \"rap serve\" first.".into(),
        })?;
    Ok((project, secret, port))
}

pub(super) fn run(ctx: &Context, env: &mut Env, command: &OrchestrateCommand) -> i32 {
    let json = ctx.json;
    let prepared = prepare(ctx);
    let (project, secret, port) = match prepared {
        Ok(found) => found,
        Err(error) => return fail(env, &error, json),
    };
    let (method, path, body) = route(&project, command);
    let (status, reply) = match call(port, method, &path, &secret, &body) {
        Ok(found) => found,
        Err(error) => {
            let error = CliError::BoardUnavailable {
                reason: format!("The board did not answer: {error}."),
            };
            return fail(env, &error, json);
        }
    };
    let value: Value = serde_json::from_str(&reply).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        let text = if json {
            output::render_json(&value)
        } else {
            format!("{} done.", command.name())
        };
        write_text(env.stdout, &text);
        return 0;
    }
    let text = if json {
        reply.trim().to_string()
    } else {
        refusal(status, &value)
    };
    write_text(env.stderr, &text);
    1
}

/// The line that says why the board refused an action. A refusal to start a run carries its
/// reason as a plain `error` string; other errors carry a message and a reason.
fn refusal(status: u16, value: &Value) -> String {
    let error = &value["error"];
    match (
        error["message"].as_str(),
        error["reason"].as_str(),
        error.as_str(),
    ) {
        (Some(message), Some(reason), _) => format!("Error: {message} {reason}"),
        (_, _, Some(reason)) if !reason.trim().is_empty() => format!("Error: {}", reason.trim()),
        _ => format!("Error: the board answered {status}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunked_body_is_joined() {
        assert_eq!(
            unchunk("5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"),
            "hello world"
        );
    }
    #[test]
    fn a_refused_run_says_why() {
        let reason = "Waiting for a worktree: 1 of 1 worktrees exist.";
        assert_eq!(
            refusal(409, &serde_json::json!({ "error": reason })),
            format!("Error: {reason}")
        );
        let coded = serde_json::json!({ "error": { "message": "No task.", "reason": "Gone." } });
        assert_eq!(refusal(404, &coded), "Error: No task. Gone.");
        assert_eq!(
            refusal(500, &serde_json::Value::Null),
            "Error: the board answered 500."
        );
    }
}
