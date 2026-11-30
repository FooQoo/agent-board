//! The agent a request without a target card is planned by: the project's planning default.

use super::*;

/// What the planning default of a project is, as far as starting a plan goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanningAgent {
    /// No live agent is the planning default.
    NoDefault,
    /// The planning default has no tool.
    NoTool { agent_id: String },
    /// The planning default and its tool.
    Ready { agent_id: String, tool: String },
}

impl FileStore {
    /// The project's planning default and its tool.
    pub fn planning_agent(&self, project: &ProjectId) -> Result<PlanningAgent, CliError> {
        let dir = layout::project_dir(self.shared_dir(), project);
        let file: AgentsFile = load(self.shared_dir(), &agents_path(&dir))?;
        Ok(match file.planning_default() {
            None => PlanningAgent::NoDefault,
            Some(agent) => match &agent.tool {
                None => PlanningAgent::NoTool {
                    agent_id: agent.id.clone(),
                },
                Some(tool) => PlanningAgent::Ready {
                    agent_id: agent.id.clone(),
                    tool: tool.clone(),
                },
            },
        })
    }
}
