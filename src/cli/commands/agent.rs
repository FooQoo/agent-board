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
                human.push_str(&format!(
                    "{}  {}  {}  {}  [{}]\n",
                    agent.id,
                    agent.name,
                    roles,
                    agent.tool.as_deref().unwrap_or("no tool"),
                    state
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
