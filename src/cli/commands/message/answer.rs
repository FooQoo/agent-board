//! `message answer`: a person's answer, given in the chat or on the command line.

use std::time::Duration;

use serde_json::{Value, json};

use super::multipart::Multipart;
use super::{Printed, answer_text, data_dir, ensure_serving, finish};
use crate::business::decisions::RequestImage;
use crate::business::decisions::record::QuestionStatus;
use crate::cli::args::{AnswerViaArg, MessageAnswerArgs, read_reason};
use crate::cli::commands::local_http::{self, LocalRequest};
use crate::cli::run::write_text;
use crate::cli::{Context, Env, errors, output};
use crate::error::CliError;

/// How long the board may take to save the answers and run what follows them.
const CALL_TIMEOUT: Duration = Duration::from_secs(90);

/// An image file named by `--image`, stored under its own file name.
fn read_image(path: &std::path::Path) -> Result<RequestImage, CliError> {
    let bytes = std::fs::read(path).map_err(|e| CliError::FileError {
        action: crate::error::FileAction::Read,
        file: path.display().to_string(),
        reason: e.to_string(),
    })?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| CliError::InvalidValue {
            field: "image".into(),
            reason: "--image needs a file path.".into(),
        })?;
    Ok(RequestImage { name, bytes })
}

/// What the command prints and returns when the answer is refused.
struct Refusal {
    body: Value,
    human: String,
    exit: i32,
}

impl From<&CliError> for Refusal {
    fn from(error: &CliError) -> Self {
        Self {
            body: error.body(),
            human: errors::human(error),
            exit: error.exit_code(),
        }
    }
}

/// The exit code of a refusal the board sent, as `CliError::exit_code` gives it for the same
/// error when the command saved the answer itself.
fn exit_of(code: &str) -> i32 {
    match code {
        "project_not_found" | "folder_unbound" | "bound_project_missing" => 4,
        "message_not_found" | "task_not_found" => 3,
        "invalid_argument"
        | "invalid_value"
        | "content_language_mismatch"
        | "choice_unknown"
        | "message_type_mismatch" => 2,
        _ => 1,
    }
}

fn unavailable(reason: impl Into<String>) -> Refusal {
    Refusal::from(&CliError::BoardUnavailable {
        reason: reason.into(),
    })
}

/// The board's reply to the answer: the saved questions, or the refusal.
fn call(
    ctx: &Context,
    project: &crate::domain::ProjectId,
    via: &str,
    item: &Value,
    images: &[RequestImage],
) -> Result<Value, Refusal> {
    // The body is built first: a check that needs no server fails before one is started.
    let mut form = Multipart::new();
    form.text(
        "metadata",
        &json!({"answers": [item], "via": via}).to_string(),
    );
    let id = item["questionId"].as_str().unwrap_or_default();
    for image in images {
        form.file(&format!("images.{id}"), &image.name, &image.bytes)
            .map_err(|e| Refusal::from(&e))?;
    }
    let dir = data_dir(ctx.files.shared_dir());
    ensure_serving(ctx).map_err(|e| Refusal::from(&e))?;
    let port = crate::paths::read_serve_info_in(&dir)
        .map(|info| info.port)
        .ok_or_else(|| unavailable("No running server was found. Run \"agboard serve\" first."))?;
    let secret = crate::server::cli_secret::read(&dir).ok_or_else(|| {
        unavailable("The running server has no command secret. Restart it with \"agboard serve\".")
    })?;
    let content_type = form.content_type();
    let path = format!("/api/projects/{project}/messages/answers/multipart");
    let (status, reply) = local_http::call(&LocalRequest {
        port,
        method: "POST",
        path: &path,
        headers: &[("X-Agboard-Cli", &secret)],
        content_type: Some(&content_type),
        body: &form.finish(),
        timeout: CALL_TIMEOUT,
    })
    .map_err(|error| saved_anyway(ctx, project, id, &error))?;
    let body: Value = serde_json::from_str(&reply).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(body);
    }
    let error = &body["error"];
    match (error["code"].as_str(), error["message"].as_str()) {
        (Some(code), Some(message)) => Err(Refusal {
            human: format!(
                "Error: {message}\nReason: {}\n",
                error["reason"].as_str().unwrap_or_default()
            ),
            exit: exit_of(code),
            body,
        }),
        _ => Err(unavailable(match error.as_str() {
            Some(reason) if !reason.trim().is_empty() => reason.trim().to_owned(),
            _ => format!("The board answered {status}."),
        })),
    }
}

/// When the board did not reply in time, the answer may still be saved, because the board saves
/// it before the steps that follow. A recorded answer is then reported as the conflict it is,
/// with the recorded answer printed, rather than as an unavailable board.
fn saved_anyway(
    ctx: &Context,
    project: &crate::domain::ProjectId,
    id: &str,
    error: &std::io::Error,
) -> Refusal {
    match ctx.files.question(project, id) {
        Ok(question) if question.reply.is_some() => Refusal::from(&CliError::QuestionAnswered {
            ids: vec![id.to_owned()],
        }),
        _ => unavailable(format!("The board did not answer: {error}.")),
    }
}

/// Answer through the board's own answer route, as the screen does, so the steps that follow
/// an answer (stopping a held final result, a notice's "Redo" and "Stop", the questions of
/// automatic recovery) run as they do there. A server is started when none runs.
pub(super) fn run(ctx: &mut Context, env: &mut Env, args: &MessageAnswerArgs) -> i32 {
    let via = match args.via {
        AnswerViaArg::Chat => "chat",
        AnswerViaArg::Cli => "cli",
    };
    let prepared = (|| {
        let text = read_reason(args.text.as_deref(), args.text_file.as_deref())?;
        let images = args
            .images
            .iter()
            .map(|path| read_image(path))
            .collect::<Result<Vec<_>, _>>()?;
        Ok::<_, CliError>((text, images, ctx.project_id()?.clone()))
    })();
    let (text, images, project) = match prepared {
        Ok(found) => found,
        Err(error) => return refused(ctx, env, Refusal::from(&error), None),
    };
    let item = json!({
        "questionId": args.id,
        "choiceId": args.choice,
        "text": text,
    });
    match call(ctx, &project, via, &item, &images) {
        Ok(reply) => {
            let questions = reply["questions"].as_array().cloned().unwrap_or_default();
            let human = questions
                .iter()
                .filter_map(|q| {
                    let reply = q.get("reply").filter(|r| !r.is_null())?;
                    let part = |key: &str| reply[key].as_str();
                    let line = match (part("choiceLabel"), part("text")) {
                        (Some(label), Some(text)) => format!("{label} — {text}"),
                        (Some(one), None) | (None, Some(one)) => one.to_owned(),
                        (None, None) => String::new(),
                    };
                    Some(format!("Answered {}: {line}\n", q["id"].as_str()?))
                })
                .collect();
            finish(
                ctx,
                env,
                Printed {
                    // The board already told its pages about the change.
                    changed: false,
                    human,
                    json: json!({"questions": questions}),
                },
            )
        }
        Err(refusal) => refused(ctx, env, refusal, Some((project, args.id.clone()))),
    }
}

/// A refusal. When the question was answered or withdrawn first, the recorded state is
/// printed with the error, so the agent can compare it with the answer it got in the chat.
fn refused(
    ctx: &Context,
    env: &mut Env,
    refusal: Refusal,
    context: Option<(crate::domain::ProjectId, String)>,
) -> i32 {
    let conflict = matches!(
        refusal.body["error"]["code"].as_str(),
        Some("question_answered" | "question_withdrawn")
    );
    let recorded = match (&context, conflict) {
        (Some((project, id)), true) => ctx.files.question(project, id).ok(),
        _ => None,
    };
    let text = if ctx.json {
        let mut value = refusal.body;
        if let Some(question) = &recorded {
            value["questions"] = json!([question]);
        }
        format!("{}\n", output::render_json(&value))
    } else {
        let mut text = refusal.human;
        if let Some(q) = &recorded {
            match (&q.reply, q.status) {
                (Some(a), _) => text.push_str(&format!(
                    "Recorded answer of {}: {}\n",
                    q.id,
                    answer_text(a)
                )),
                (None, QuestionStatus::Withdrawn) => {
                    text.push_str(&format!("{} was withdrawn.\n", q.id));
                }
                (None, _) => {}
            }
        }
        text
    };
    write_text(env.stderr, &text);
    refusal.exit
}
