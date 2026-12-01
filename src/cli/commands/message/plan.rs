//! `message send --plan`: the request goes through the board's own send route, as from the
//! screen with planning on, because only the running server can start the planning session.
//! The command proves itself with the server's CLI secret (`server::cli_secret`).

use std::time::Duration;

use serde_json::Value;

use super::{Printed, data_dir, ensure_serving};
use crate::cli::Context;
use crate::cli::commands::local_http::{self, LocalRequest};
use crate::error::CliError;
use crate::file_store::RequestImage;

/// How long the board may take to save the request and queue its planning run.
const CALL_TIMEOUT: Duration = Duration::from_secs(90);

pub(super) fn send(
    ctx: &Context,
    text: &str,
    images: &[RequestImage],
    agent_id: Option<&str>,
) -> Result<Printed, CliError> {
    let project = ctx.project_id()?;
    let dir = data_dir(ctx.files.shared_dir());
    ensure_serving(ctx)?;
    let port = crate::paths::read_serve_info_in(&dir)
        .map(|info| info.port)
        .ok_or_else(|| unavailable("No running server was found. Run \"agboard serve\" first."))?;
    let secret = crate::server::cli_secret::read(&dir).ok_or_else(|| {
        unavailable("The running server has no command secret. Restart it with \"agboard serve\".")
    })?;

    let mut form = Multipart::new();
    form.text("text", text);
    form.text("plan", "true");
    if let Some(id) = agent_id {
        form.text("agentId", id);
    }
    for image in images {
        form.file("images", &image.name, &image.bytes)?;
    }
    let content_type = form.content_type();
    let path = format!("/api/projects/{project}/messages/requests");
    let (status, reply) = local_http::call(&LocalRequest {
        port,
        method: "POST",
        path: &path,
        headers: &[("X-Agboard-Cli", &secret)],
        content_type: Some(&content_type),
        body: &form.finish(),
        timeout: CALL_TIMEOUT,
    })
    .map_err(|error| unavailable(format!("The board did not answer: {error}.")))?;

    let json: Value = serde_json::from_str(&reply).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        return Err(CliError::InvalidValue {
            field: "plan".into(),
            reason: refusal(status, &json),
        });
    }
    let id = json["request"]["id"]
        .as_str()
        .filter(|_| json["planStarted"] == true)
        .ok_or_else(|| unavailable("The board did not confirm the planning run."))?;
    Ok(Printed {
        // The board already told its pages about the change.
        changed: false,
        human: format!("Sent request {id} and started planning.\n"),
        json,
    })
}

/// Why the board refused: a refusal to start carries a plain `error` string, other errors a
/// message and a reason.
fn refusal(status: u16, json: &Value) -> String {
    let error = &json["error"];
    match (
        error["message"].as_str(),
        error["reason"].as_str(),
        error.as_str(),
    ) {
        (Some(message), Some(reason), _) => format!("{message} {reason}"),
        (Some(message), None, _) => message.to_owned(),
        (_, _, Some(reason)) if !reason.trim().is_empty() => reason.trim().to_owned(),
        _ => format!("The board answered {status}."),
    }
}

fn unavailable(reason: impl Into<String>) -> CliError {
    CliError::BoardUnavailable {
        reason: reason.into(),
    }
}

/// A `multipart/form-data` body.
struct Multipart {
    boundary: String,
    body: Vec<u8>,
}

impl Multipart {
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Self {
            boundary: format!("agboard-cli-{}-{nanos:x}", std::process::id()),
            body: Vec::new(),
        }
    }

    fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    fn head(&mut self, disposition: &str) {
        self.body
            .extend_from_slice(format!("--{}\r\n{disposition}\r\n", self.boundary).as_bytes());
    }

    fn text(&mut self, name: &str, value: &str) {
        self.head(&format!(
            "Content-Disposition: form-data; name=\"{name}\"\r\n"
        ));
        self.body.extend_from_slice(value.as_bytes());
        self.body.extend_from_slice(b"\r\n");
    }

    fn file(&mut self, name: &str, file_name: &str, bytes: &[u8]) -> Result<(), CliError> {
        // The name goes into a header; a quote or a line break would end it early.
        if file_name.contains(['\r', '\n', '"', '\\']) {
            return Err(CliError::InvalidValue {
                field: "image".into(),
                reason: format!("The image name {file_name:?} cannot be sent to the board."),
            });
        }
        self.head(&format!(
            "Content-Disposition: form-data; name=\"{name}\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n"
        ));
        self.body.extend_from_slice(bytes);
        self.body.extend_from_slice(b"\r\n");
        Ok(())
    }

    fn finish(mut self) -> Vec<u8> {
        self.body
            .extend_from_slice(format!("--{}--\r\n", self.boundary).as_bytes());
        self.body
    }
}
