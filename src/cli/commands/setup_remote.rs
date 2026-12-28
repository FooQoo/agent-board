//! `agboard setup remote`: save the remote connection settings (Tailscale), and the optional
//! remote step of plain `agboard setup`.
//!
//! The settings are global to the data area, so no project is needed. Storage is in
//! [`crate::server::monitor_connection::settings`], which the interactive questions, the saving
//! option and the board's own dialog all share. This starts and stops nothing.
//!
//! - `--enabled`: save at once, with no question, for scripts.
//! - No option: on a terminal, show the state, check Tailscale, and ask whether the connection
//!   should be on. Without a terminal nothing is asked and the command says what to add.

use std::io::{IsTerminal, Read};
use std::path::Path;

use serde_json::json;

use super::setup_remote_tailscale as advice;
use crate::cli::Outcome;
use crate::cli::args::SetupRemoteArgs;
use crate::error::CliError;
use crate::server::monitor_connection::settings::{self as saved, APPLIES_NOTE, Change};

/// Run the command. `None` means the user answered the questions and the
/// terminal already shows the result.
pub fn run(
    data_dir: &Path,
    args: &SetupRemoteArgs,
    json: bool,
    _stdin: &mut dyn Read,
) -> Result<Option<Outcome>, CliError> {
    if args.saves() {
        let change = Change {
            enabled: args.enabled,
        };
        return Ok(Some(save(data_dir, change)?));
    }
    let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    if json || !terminal {
        return Err(CliError::InvalidArgument {
            message: "setup remote asks questions and needs a terminal for it. Without a terminal or with --json, add --enabled to save the setting.".to_string(),
            command: Some("setup".to_string()),
        });
    }
    let _ = cliclack::intro("agboard setup remote");
    ask(data_dir)?;
    Ok(None)
}

fn save(data_dir: &Path, change: Change) -> Result<Outcome, CliError> {
    let tailscale = (change.enabled == Some(true)).then(advice::check_now);
    let now = saved::apply(data_dir, change)?;
    let mut json = now.to_json();
    json["saved"] = json!(true);
    json["note"] = json!(APPLIES_NOTE);
    let mut human = format!(
        "Saved the remote connection settings.\n{}{APPLIES_NOTE}\n",
        now.human()
    );
    if let Some(advice) = tailscale {
        advice.add_to(&mut json, &mut human);
    }
    // Nothing on a board changed, so there is no project to notify.
    Ok(Outcome {
        changed: false,
        human,
        json,
    })
}

/// The optional remote step of plain `agboard setup`: asks whether to set it up and, if so,
/// runs the same questions as `agboard setup remote`. A problem here is reported and never
/// fails the setup that already ran.
pub fn offer(data_dir: &Path) {
    let question = "Set up the remote connection for the phone (Tailscale) now? You can skip this and do it later with \"agboard setup remote\".";
    if !matches!(
        cliclack::confirm(question).initial_value(false).interact(),
        Ok(true)
    ) {
        return;
    }
    if let Err(error) = ask(data_dir) {
        let _ = cliclack::log::error(format!("{} {}", error.message(), error.reason()));
    }
}

/// The questions. Shows the current state and the Tailscale check first.
fn ask(data_dir: &Path) -> Result<(), CliError> {
    let now = saved::read(data_dir)?;
    let _ = cliclack::note("Saved remote settings", now.human());
    advice::check_now().show();
    let Ok(enabled) = cliclack::confirm("Turn the remote connection on?")
        .initial_value(now.enabled)
        .interact()
    else {
        let _ = cliclack::outro_cancel("Nothing was changed.");
        return Ok(());
    };
    if enabled == now.enabled {
        let _ = cliclack::outro("Nothing was changed.");
        return Ok(());
    }
    let saved = saved::apply(
        data_dir,
        Change {
            enabled: Some(enabled),
        },
    )?;
    let _ = cliclack::note("Saved", format!("{}\n{APPLIES_NOTE}", saved.human()));
    let _ = cliclack::outro("Done.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saving_option_saves_without_a_terminal() {
        let dir = tempfile::tempdir().unwrap();
        let mut stdin: &[u8] = b"";
        let out = run(
            dir.path(),
            &SetupRemoteArgs {
                enabled: Some(false),
            },
            false,
            &mut stdin,
        )
        .unwrap()
        .unwrap();
        assert_eq!(out.json["enabled"], false);
        assert_eq!(out.json["saved"], true);
        assert_eq!(saved::read(dir.path()).unwrap().revision, 1);
    }
}
