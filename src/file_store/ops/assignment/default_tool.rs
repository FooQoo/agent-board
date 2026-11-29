//! The agent a request without a target card is planned by: the project's default agent.

use super::*;

impl FileStore {
    /// The project's default agent and its tool (`codex` or `claude-code`). `None` when the
    /// project has no live default agent, or that agent has no tool.
    pub fn default_agent_tool(
        &self,
        project: &ProjectId,
    ) -> Result<Option<(String, String)>, AgpjError> {
        let dir = layout::project_dir(self.shared_dir(), project);
        let Some(id) = registered_default_agent_id(self.shared_dir(), &dir) else {
            return Ok(None);
        };
        Ok(registered_agents(self.shared_dir(), &dir)
            .into_iter()
            .find(|agent| agent.id == id)
            .and_then(|agent| agent.tool)
            .map(|tool| (id, tool)))
    }
}
