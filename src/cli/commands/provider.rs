//! `provider ls|add|rm|test`: the registry of external ACP providers, `providers.json` in the
//! data directory. Nothing here touches the board, opens a network connection of its own, or
//! signs anyone in: `add` and `test` start the registered command once and read its ACP
//! `initialize` answer.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::cli::args::{ProviderAddArgs, ProviderArgs, ProviderCommand};
use crate::cli::output::render_json;
use crate::error::CliError;
use crate::system::providers::{
    self, ExternalProvider, INITIALIZE_WAIT, Initialized, RESERVED_IDS, ResumeMode,
};

fn invalid(field: &str, reason: impl Into<String>) -> CliError {
    CliError::InvalidValue {
        field: field.into(),
        reason: reason.into(),
    }
}

/// Run the command; the text to print and the exit code.
pub fn run(json: bool, args: &ProviderArgs) -> Result<(String, i32), CliError> {
    let path = providers::path_in(&crate::paths::data_dir()?);
    let (value, human, code) = match &args.command {
        ProviderCommand::Ls => list(&path),
        ProviderCommand::Add(add) => add_provider(&path, add)?,
        ProviderCommand::Rm(rm) => remove(&path, &rm.id)?,
        ProviderCommand::Test(test) => test_provider(&path, &test.id)?,
    };
    let text = if json {
        format!("{}\n", render_json(&value))
    } else {
        human
    };
    Ok((text, code))
}

fn view(provider: &ExternalProvider) -> Value {
    json!({
        "id": provider.id,
        "label": provider.label,
        "tool": provider.tool(),
        "command": provider.command,
        "args": provider.args,
        "resume": provider.resume.as_str().unwrap_or("advertised"),
        "planning": provider.planning,
    })
}

fn describe(said: &Result<Initialized, String>) -> (Value, String) {
    match said {
        Ok(info) => {
            let capabilities = info.capabilities();
            let mut text = format!(
                "  agent: {}{}\n  capabilities: {}\n  sign-in methods: {}\n",
                info.title
                    .as_deref()
                    .or(info.name.as_deref())
                    .unwrap_or("(not named)"),
                info.version
                    .as_ref()
                    .map_or_else(String::new, |v| format!(" {v}")),
                if capabilities.is_empty() {
                    "none advertised".to_owned()
                } else {
                    capabilities.join(", ")
                },
                if info.auth_methods.is_empty() {
                    "none".to_owned()
                } else {
                    info.auth_methods.join(", ")
                },
            );
            if !info.auth_methods.is_empty() {
                text.push_str("  Sign in with the provider's own CLI; the board never does.\n");
            }
            let value = json!({
                "ok": true,
                "name": info.name,
                "title": info.title,
                "version": info.version,
                "protocolVersion": info.protocol_version,
                "capabilities": capabilities,
                "authMethods": info.auth_methods,
            });
            (value, text)
        }
        Err(reason) => (
            json!({ "ok": false, "error": reason }),
            format!("  initialize failed: {reason}\n"),
        ),
    }
}

fn list(path: &std::path::Path) -> (Value, String, i32) {
    let loaded = providers::load_from(path);
    let mut human = String::new();
    for p in &loaded.providers {
        human.push_str(&format!(
            "{}  {}  {} {}\n",
            p.id,
            p.label,
            p.command,
            p.args.join(" ")
        ));
    }
    if human.is_empty() {
        human.push_str("No external providers are registered.\n");
    }
    for note in &loaded.notes {
        human.push_str(&format!("note: {note}\n"));
    }
    let value = json!({
        "providers": loaded.providers.iter().map(view).collect::<Vec<_>>(),
        "notes": loaded.notes,
    });
    (value, human, 0)
}

fn env_of(items: &[String]) -> Result<BTreeMap<String, String>, CliError> {
    items
        .iter()
        .map(|item| match item.split_once('=') {
            Some((name, value)) if !name.is_empty() => Ok((name.to_owned(), value.to_owned())),
            _ => Err(invalid("env", "Give each variable as NAME=VALUE.")),
        })
        .collect()
}

fn add_provider(
    path: &std::path::Path,
    add: &ProviderAddArgs,
) -> Result<(Value, String, i32), CliError> {
    let (command, rest) = add
        .command
        .split_first()
        .ok_or_else(|| invalid("command", "Give the command after --."))?;
    let env = env_of(&add.env)?;
    let taken = providers::ids_in(path);
    let said = providers::initialize(command, rest, &env, INITIALIZE_WAIT);
    let (base, derived_label) = providers::identity(said.as_ref().ok(), command);
    let id = match &add.id {
        Some(id) if !providers::is_slug(id) => {
            return Err(invalid(
                "id",
                "The id must be 1 to 32 characters of a-z, 0-9, - and _.",
            ));
        }
        Some(id) if RESERVED_IDS.contains(&id.as_str()) => {
            return Err(invalid(
                "id",
                format!("\"{id}\" is reserved for a built-in tool."),
            ));
        }
        Some(id) if taken.contains(id) => {
            return Err(invalid(
                "id",
                format!("\"{id}\" is already registered; remove it first."),
            ));
        }
        Some(id) => id.clone(),
        None => providers::unique_id(&base, |id| taken.iter().any(|t| t == id)),
    };
    let label = add
        .label
        .as_deref()
        .map_or(derived_label, |l| l.trim().to_owned());
    if label.is_empty() || label.chars().count() > 50 || label.chars().any(char::is_control) {
        return Err(invalid(
            "label",
            "The label must be one line of 1 to 50 characters.",
        ));
    }
    let provider = ExternalProvider {
        id,
        label,
        command: command.clone(),
        args: rest.to_vec(),
        env,
        resume: match add.resume.as_deref() {
            Some("resume") => ResumeMode::Resume,
            Some("load") => ResumeMode::Load,
            Some("none") => ResumeMode::Never,
            _ => ResumeMode::Advertised,
        },
        planning: !add.no_planning,
        cwd_arg: add.cwd_arg.clone(),
    };
    providers::upsert(path, &provider).map_err(|reason| invalid("providers.json", reason))?;
    let (said_json, said_text) = describe(&said);
    let human = format!(
        "Registered {} as {}.\n  tool: {}\n{said_text}",
        provider.id,
        provider.label,
        provider.tool()
    );
    Ok((
        json!({ "provider": view(&provider), "initialize": said_json }),
        human,
        0,
    ))
}

fn remove(path: &std::path::Path, id: &str) -> Result<(Value, String, i32), CliError> {
    let removed =
        providers::remove(path, id).map_err(|reason| invalid("providers.json", reason))?;
    if !removed {
        return Err(invalid("id", format!("No provider has the id \"{id}\".")));
    }
    Ok((json!({ "removed": id }), format!("Removed {id}.\n"), 0))
}

fn test_provider(path: &std::path::Path, id: &str) -> Result<(Value, String, i32), CliError> {
    let loaded = providers::load_from(path);
    let provider = loaded
        .providers
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| invalid("id", format!("No provider has the id \"{id}\".")))?;
    let said = providers::initialize(
        &provider.command,
        &provider.args,
        &provider.env,
        INITIALIZE_WAIT,
    );
    let (said_json, said_text) = describe(&said);
    let code = i32::from(said.is_err());
    let human = format!("{} ({})\n{said_text}", provider.id, provider.label);
    Ok((
        json!({ "provider": view(provider), "initialize": said_json }),
        human,
        code,
    ))
}
