//! `agboard setup` on the command line.
//!
//! On a terminal the agents are chosen with a cliclack prompt (when `--agent`
//! is not given), the plan is shown, and nothing happens until the user
//! answers yes. `--yes` answers it in advance. Without a terminal, or with
//! `--json`, nothing is asked: setup needs `--agent`, and `--yes` or
//! `--dry-run`, so a script never waits for input.
//!
//! Exit codes: 0 for success, a cancel, or nothing to do; 2 for a bad command
//! line.

use std::io::IsTerminal;

use crate::cli::args::SetupAgentArg;
use crate::error::CliError;
use crate::setup::{self, Agent, SetupEnv, SetupOptions, SetupReport};

/// What the command line asked for.
pub struct Request {
    pub agent: Option<SetupAgentArg>,
    pub yes: bool,
    pub dry_run: bool,
    pub json: bool,
}

/// What a run printed and its exit code.
pub enum Finished {
    Report(SetupReport),
    Cancelled,
}

pub fn run(request: &Request) -> Result<Finished, CliError> {
    let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let interactive = terminal && !request.json;
    if !interactive {
        if request.agent.is_none() {
            return Err(invalid(
                "setup asks which agent to set up and needs a terminal for it. Without a terminal or with --json, add --agent codex, claude, or all.",
            ));
        }
        if !request.yes && !request.dry_run {
            return Err(invalid(
                "setup asks for a confirmation and needs a terminal for it; it never reads a pipe. Add --yes to agree in advance, or --dry-run to see the plan.",
            ));
        }
    }
    let env = SetupEnv::from_process();
    let agents = match request.agent {
        Some(SetupAgentArg::Codex) => vec![Agent::Codex],
        Some(SetupAgentArg::Claude) => vec![Agent::Claude],
        Some(SetupAgentArg::All) => Agent::ALL.to_vec(),
        None => match choose_agents() {
            Some(agents) => agents,
            None => return Ok(Finished::Cancelled),
        },
    };
    let options = SetupOptions {
        agents,
        dry_run: request.dry_run,
    };
    let prepared = setup::prepare(&env, &options)?;
    if interactive && !request.dry_run && !request.yes && prepared.has_work() {
        let _ = cliclack::note("agboard setup", prepared.describe());
        match cliclack::confirm("Apply these changes?")
            .initial_value(true)
            .interact()
        {
            Ok(true) => {}
            _ => {
                let _ = cliclack::outro_cancel("Nothing was changed.");
                return Ok(Finished::Cancelled);
            }
        }
    }
    let report = setup::execute(prepared)?;
    // The optional remote step: only where a person is being asked things anyway.
    if interactive
        && !request.yes
        && !request.dry_run
        && let Ok(dir) = crate::paths::data_dir()
    {
        super::setup_remote::offer(&dir);
    }
    Ok(Finished::Report(report))
}

/// Asks which agents to set up. `None` when the user cancels.
fn choose_agents() -> Option<Vec<Agent>> {
    let _ = cliclack::intro("agboard setup");
    let both = "both";
    let picked = cliclack::select("Which agent do you use with Agent Board?")
        .item("codex", "Codex", "")
        .item("claude", "Claude Code", "")
        .item(both, "Both", "Codex and Claude Code")
        .initial_value(both)
        .interact()
        .ok()?;
    Some(match picked {
        "codex" => vec![Agent::Codex],
        "claude" => vec![Agent::Claude],
        _ => Agent::ALL.to_vec(),
    })
}

fn invalid(message: &str) -> CliError {
    CliError::InvalidArgument {
        message: message.to_string(),
        command: Some("setup".to_string()),
    }
}
