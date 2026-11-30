//! `agent ls`: reading the agents. Registering and renaming agents are a person's actions in the
//! web UI.

use serde_json::json;

use crate::cli::args::{AgentArgs, AgentCommand};
use crate::cli::{Context, Outcome};
use crate::error::CliError;

pub fn agent(ctx: &mut Context, args: &AgentArgs) -> Result<Outcome, CliError> {
    match args.command {
        AgentCommand::Ls => {
            let agents = ctx.files.list_agents(ctx.project_id()?)?;
            let mut human = String::new();
            for agent in &agents {
                let state = match (&agent.archived_at, &agent.connection) {
                    (Some(_), _) => "deleted",
                    (None, Some(_)) => "connected",
                    (None, None) => "not connected",
                };
                let roles = match (agent.roles.planning, agent.roles.execution) {
                    (true, true) => "planning, execution",
                    (true, false) => "planning",
                    (false, true) => "execution",
                    (false, false) => "no role",
                };
                let defaults: Vec<&str> = [
                    (agent.is_planning_default, "planning default"),
                    (agent.is_execution_default, "execution default"),
                ]
                .into_iter()
                .filter_map(|(on, label)| on.then_some(label))
                .collect();
                let defaults = if defaults.is_empty() {
                    String::new()
                } else {
                    format!("  ({})", defaults.join(", "))
                };
                human.push_str(&format!(
                    "{}  {}  {}  {}  [{}]{}\n",
                    agent.id,
                    agent.name,
                    roles,
                    agent.tool.as_deref().unwrap_or("no tool"),
                    state,
                    defaults
                ));
            }
            if human.is_empty() {
                human.push_str("No agents are registered.\n");
            }
            Ok(Outcome {
                changed: false,
                human,
                json: json!({"agents": agents}),
            })
        }
    }
}
