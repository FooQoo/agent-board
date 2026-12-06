//! The agent a request without a target card is planned by: the first live agent with the
//! planning role ([`AgentsFile::agent_for_role`]).

use super::*;

/// The agent that plans a request, as far as starting a plan goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanningAgent {
    /// The agent has no tool.
    NoTool { agent_id: String },
    /// The agent and its tool.
    Ready { agent_id: String, tool: String },
}

impl FileStore {
    /// The agent that plans a request and its tool. No agent with the planning role is
    /// [`CliError::NoAgentForRole`].
    pub fn planning_agent(&self, project: &ProjectId) -> Result<PlanningAgent, CliError> {
        let dir = layout::project_dir(self.shared_dir(), project);
        let file: AgentsFile = load(self.shared_dir(), &agents_path(&dir))?;
        let agent_id = file.agent_for_role(AgentRole::Planning, None)?;
        let agent = find_agent(&file, &agent_id)?;
        Ok(match &agent.tool {
            None => PlanningAgent::NoTool { agent_id },
            Some(tool) => PlanningAgent::Ready {
                agent_id,
                tool: tool.clone(),
            },
        })
    }
}
