//! The planning phase: what a run would do, found without changing anything.
//! The settings files are read and planned; a settings file that cannot be
//! used stops the whole run.

use std::path::PathBuf;

use super::plan::{self, Target};
use super::{Agent, SetupEnv, SetupOptions, env};
use crate::error::CliError;

/// Everything a run would do, before anything is done.
#[derive(Debug)]
pub struct Prepared {
    pub dry_run: bool,
    pub data_dir: PathBuf,
    pub shared_dir: PathBuf,
    pub agents: Vec<AgentPlan>,
}

/// One agent's part of the plan.
#[derive(Debug)]
pub struct AgentPlan {
    pub agent: Agent,
    pub targets: Vec<Target>,
    /// Steps the user has to take by hand.
    pub manual: Vec<String>,
    /// The agent already runs every command without a sandbox (Codex with
    /// `danger-full-access`), so it needs no access.
    pub full_access: bool,
}

impl AgentPlan {
    /// The files this run would change.
    pub fn changed_targets(&self) -> impl Iterator<Item = &Target> {
        self.targets
            .iter()
            .filter(|target| target.planned.is_some())
    }
}

/// Plans a run. Fails only when the data directory cannot be resolved or a
/// settings file cannot be used, before anything is written.
pub fn prepare(env: &SetupEnv, options: &SetupOptions) -> Result<Prepared, CliError> {
    let data_dir = env.data_dir()?;
    let root = data_dir
        .to_str()
        .ok_or_else(|| CliError::BoardUnavailable {
            reason: "The data directory path is not UTF-8. Set AGBOARD_HOME to a UTF-8 path."
                .into(),
        })?
        .to_string();
    let shared_dir = data_dir.join("shared");
    let mut agents = Vec::new();
    for agent in Agent::ALL {
        if options.agents.contains(&agent) {
            agents.push(plan_agent(env, agent, &root)?);
        }
    }
    Ok(Prepared {
        dry_run: options.dry_run,
        data_dir,
        shared_dir,
        agents,
    })
}

fn plan_agent(env: &SetupEnv, agent: Agent, root: &str) -> Result<AgentPlan, CliError> {
    let config = match agent {
        Agent::Codex => env.codex_config()?,
        Agent::Claude => env.claude_settings()?,
    };
    let settings = plan::plan(agent, &config, root)?;
    Ok(AgentPlan {
        agent,
        targets: vec![settings.target],
        manual: settings.manual.into_iter().collect(),
        full_access: settings.full_access,
    })
}

impl Prepared {
    /// The plan for a person, shown before the confirmation question.
    pub fn describe(&self) -> String {
        let mut text = format!("Data directory: {}\n", env::display(&self.data_dir));
        for plan in &self.agents {
            text.push_str(&format!("\n{}\n", plan.agent.label()));
            let mut changes = plan.changed_targets().peekable();
            if changes.peek().is_none() && plan.manual.is_empty() {
                text.push_str(&format!("  {}\n", no_change(plan)));
            }
            for target in changes {
                text.push_str(&format!("  {}\n", env::display(&target.config_path)));
                for change in &target.changes {
                    text.push_str(&format!("    - {change}\n"));
                }
            }
            for step in &plan.manual {
                text.push_str(&format!("  manual step: {step}\n"));
            }
        }
        text
    }

    /// Whether the run would create or change anything.
    pub fn has_work(&self) -> bool {
        !self.shared_dir.is_dir()
            || self
                .agents
                .iter()
                .any(|plan| plan.changed_targets().next().is_some())
    }
}

/// Why an agent needs no change, in one line.
pub(super) fn no_change(plan: &AgentPlan) -> &'static str {
    if plan.full_access {
        "runs without a sandbox, so it needs no access"
    } else {
        "already has access to the shared folder"
    }
}
