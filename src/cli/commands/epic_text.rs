//! Helpers of `epic`: the language check of an agent's text and the parsing of list options.

use crate::cli::Context;
use crate::cli::args::{EpicAddArgs, EpicEditArgs};
use crate::domain::Actor;
use crate::error::CliError;
use crate::file_store::validate::EpicId;

pub(super) fn check_add(ctx: &Context, args: &EpicAddArgs) -> Result<(), CliError> {
    if args.actor.actor() == Actor::Ai {
        crate::content_language::ensure(ctx.files.shared_dir(), &[&args.name])?;
    }
    Ok(())
}

/// The new name and the new lines of the document of `epic edit`, which has no actor flag.
pub(super) fn check_edit(
    ctx: &Context,
    id: &EpicId,
    args: &EpicEditArgs,
    document: Option<&str>,
) -> Result<(), CliError> {
    let shared = ctx.files.shared_dir();
    if let Some(name) = &args.name {
        crate::content_language::ensure(shared, &[name])?;
    }
    if let Some(text) = document {
        let previous = ctx
            .files
            .epic(ctx.project_id()?, id)
            .ok()
            .map(|e| e.document);
        crate::content_language::ensure_document(shared, [text], previous.as_deref())?;
    }
    Ok(())
}

pub(super) fn check_reason(ctx: &Context, actor: Actor, reason: &str) -> Result<(), CliError> {
    if actor == Actor::Ai {
        crate::content_language::ensure(ctx.files.shared_dir(), &[reason])?;
    }
    Ok(())
}

/// The `--waves` values, one per wave: a task ID or task IDs joined by commas.
/// Blank values are dropped, so a single empty value clears the order.
pub(super) fn parse_waves(values: &[String]) -> Result<Vec<Vec<i64>>, CliError> {
    let invalid = || {
        CliError::InvalidValue {
        field: "waves".to_string(),
        reason: "Give one value per wave, a task ID or task IDs joined by commas, for example --waves 24 25,26."
            .to_string(),
    }
    };
    let mut waves = Vec::new();
    for value in values.iter().filter(|value| !value.trim().is_empty()) {
        let wave = value
            .split(',')
            .map(|part| part.trim().parse::<i64>().map_err(|_| invalid()))
            .collect::<Result<Vec<i64>, CliError>>()?;
        waves.push(wave);
    }
    Ok(waves)
}

/// `--tasks 12,13`: task numbers joined by commas.
pub(super) fn parse_task_ids(text: &str) -> Result<Vec<i64>, CliError> {
    let invalid = || CliError::InvalidValue {
        field: "tasks".into(),
        reason: "Give task numbers joined by commas, for example 12,13.".into(),
    };
    let ids: Vec<i64> = text
        .split(',')
        .map(|part| part.trim().parse::<i64>().map_err(|_| invalid()))
        .collect::<Result<_, _>>()?;
    if ids.is_empty() || ids.iter().any(|n| *n < 1) {
        return Err(invalid());
    }
    Ok(ids)
}
