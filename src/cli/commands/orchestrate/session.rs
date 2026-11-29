//! `orchestrate status` and `orchestrate end`.

use serde_json::json;

use super::{Printed, asked_by, open_request};
use crate::agent::orchestrator_identity as identity;
use crate::cli::Context;
use crate::cli::commands::message::data_dir;
use crate::domain::Actor;
use crate::error::CliError;

pub(super) fn status(ctx: &Context) -> Result<Printed, CliError> {
    let project = ctx.project_id()?.clone();
    let data = data_dir(ctx.files.shared_dir());
    let Ok((who, _)) = identity::detect() else {
        return Ok((
            json!({"session": null, "request": null, "connection": null}),
            "No Claude Code or Codex session found above this command.".into(),
            false,
        ));
    };
    let now = ctx.clock.now();
    let latest = ctx
        .files
        .approval_requests(&project)?
        .into_iter()
        .rev()
        .find(|q| q.approval.as_ref().is_some_and(|a| asked_by(a, &who)));
    let connection = match identity::load_secret(&data, &who) {
        Some(secret) => ctx.files.orchestrator_connection_of(&project, &secret)?,
        None => None,
    };
    let request = latest.as_ref().map(|q| {
        let state = if q.approval_expired(now) {
            "expired"
        } else {
            q.state().as_str()
        };
        let phrase = q.approval.as_ref().map(|a| a.phrase.clone());
        json!({"id": q.id, "state": state, "phrase": phrase})
    });
    let human = match (&connection, &request) {
        (Some(_), _) => format!(
            "This chat ({}) works as an orchestrator.",
            who.session_label
        ),
        (None, Some(found)) => format!(
            "This chat ({}): request {} is {}.",
            who.session_label,
            found["id"].as_str().unwrap_or_default(),
            found["state"].as_str().unwrap_or_default()
        ),
        (None, None) => format!("This chat ({}) has made no request.", who.session_label),
    };
    let session = json!({
        "tool": who.tool,
        "pid": who.pid,
        "workingFolder": who.working_folder,
        "sessionLabel": who.session_label,
    });
    Ok((
        json!({"session": session, "request": request, "connection": connection}),
        human,
        false,
    ))
}

pub(super) fn end(ctx: &Context) -> Result<Printed, CliError> {
    let project = ctx.project_id()?.clone();
    let data = data_dir(ctx.files.shared_dir());
    let (who, _) = identity::detect()?;
    let now = ctx.clock.now();
    let withdrawn = match open_request(ctx, &project, &who)? {
        Some(question) => {
            ctx.files
                .withdraw_message(&project, &question.id, Actor::Ai, now)?;
            Some(question.id)
        }
        None => None,
    };
    let ended = match identity::load_secret(&data, &who) {
        Some(secret) => ctx
            .files
            .end_orchestrator_connection(&project, &secret, now)?,
        None => false,
    };
    identity::remove_secret(&data, &who);
    let human = if withdrawn.is_none() && !ended {
        "Nothing to end: this chat has no request and no connection.".to_string()
    } else {
        format!(
            "Ended. Withdrawn request: {}. Connection ended: {}.",
            withdrawn.as_deref().unwrap_or("none"),
            if ended { "yes" } else { "no" }
        )
    };
    let changed = withdrawn.is_some() || ended;
    Ok((
        json!({"withdrawn": withdrawn, "ended": ended}),
        human,
        changed,
    ))
}
