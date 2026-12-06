//! The two roles of an agent, and the one rule that picks the agent for a role: the chosen agent,
//! or else the first live agent with the role. Nothing about the pick is stored.

use super::model::{AgentRecord, AgentRoles, AgentsFile};
use crate::error::CliError;

/// One of the two roles an agent can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentRole {
    Planning,
    Execution,
}

impl AgentRole {
    /// The role's name in messages: `planning` or `execution`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Planning => "planning",
            Self::Execution => "execution",
        }
    }
}

impl AgentRoles {
    /// Whether these roles include `role`.
    pub const fn has(self, role: AgentRole) -> bool {
        match role {
            AgentRole::Planning => self.planning,
            AgentRole::Execution => self.execution,
        }
    }
}

/// The number of an agent ID (`A-<n>`), for ordering agents by ID.
fn id_number(id: &str) -> u64 {
    id.strip_prefix("A-")
        .and_then(|n| n.parse().ok())
        .unwrap_or(u64::MAX)
}

impl AgentsFile {
    /// The first live agent, by ID, that has `role`. Nothing is stored: the answer follows the
    /// roles as they are now.
    pub fn first_with_role(&self, role: AgentRole) -> Option<&AgentRecord> {
        self.agents
            .iter()
            .filter(|agent| agent.archived_at.is_none() && agent.roles.has(role))
            .min_by_key(|agent| id_number(&agent.id))
    }

    /// The agent of an AI card that names `stored`: that agent, or, when the card names none, the
    /// first live agent with the execution role. `None` when it names none and no agent has the
    /// role. This is the one place a card without an agent is given the default one: the card
    /// views, the run that starts, and every check of who owns a card read it here.
    pub fn agent_of_card(&self, stored: Option<&str>) -> Option<String> {
        self.agent_for_role(AgentRole::Execution, stored).ok()
    }

    /// The agent that takes `role`: the chosen one when there is one, otherwise the first live
    /// agent with the role, otherwise an error with the reason. This is the one place that rule
    /// lives; planning a request, running a card that names no agent, and the agent an epic
    /// starts with all use it.
    pub fn agent_for_role(
        &self,
        role: AgentRole,
        chosen: Option<&str>,
    ) -> Result<String, CliError> {
        if let Some(id) = chosen {
            return Ok(id.to_owned());
        }
        self.first_with_role(role)
            .map(|agent| agent.id.clone())
            .ok_or_else(|| CliError::NoAgentForRole {
                role: role.as_str().into(),
            })
    }
}

impl crate::business::store::FileStore {
    /// The agent of the AI card `id` as it runs: its own, or the default one when it names none
    /// ([`AgentsFile::agent_of_card`]). `None` for a person's card, and for an AI card that names
    /// no agent when no agent has the execution role.
    pub(crate) fn agent_of_card(
        &self,
        project: &crate::domain::ProjectId,
        id: i64,
    ) -> Result<Option<String>, CliError> {
        let task =
            crate::business::store::reader::read_task_strict(self.shared_dir(), project, id)?;
        if task.assignee != crate::domain::Assignee::Ai {
            return Ok(None);
        }
        Ok(self.default_agent_of(project, task.agent_id.as_deref()))
    }

    /// The agent of an AI card that names `stored` ([`AgentsFile::agent_of_card`]), with the
    /// registry read without preparing anything.
    pub(crate) fn default_agent_of(
        &self,
        project: &crate::domain::ProjectId,
        stored: Option<&str>,
    ) -> Option<String> {
        let dir = crate::business::store::layout::project_dir(self.shared_dir(), project);
        super::registered_agents(self.shared_dir(), &dir).agent_of_card(stored)
    }

    /// The live agents that can run a card (the execution role and a tool), in ID order. The
    /// registry is read without preparing anything; one that cannot be read has none.
    pub(crate) fn execution_agents(&self, project: &crate::domain::ProjectId) -> Vec<AgentRecord> {
        let dir = crate::business::store::layout::project_dir(self.shared_dir(), project);
        let mut agents: Vec<AgentRecord> = super::registered_agents(self.shared_dir(), &dir)
            .agents
            .into_iter()
            .filter(|agent| {
                agent.archived_at.is_none()
                    && agent.roles.has(AgentRole::Execution)
                    && agent.tool.is_some()
            })
            .collect();
        agents.sort_by_key(|agent| id_number(&agent.id));
        agents
    }

    /// Resolve the live agent for a card: its assigned `agent_id`, or the first live agent with
    /// the execution role when `agent_id` is `None`. Returns `Ok(None)` when the card's assigned
    /// agent was deleted (archived) or is no longer registered, and `Err(CliError::NoAgentForRole)`
    /// when the card has no agent and no live agent has the execution role.
    pub(crate) fn execution_agent(
        &self,
        project: &crate::domain::ProjectId,
        agent_id: Option<&str>,
    ) -> Result<Option<AgentRecord>, CliError> {
        let shared = self.shared_dir();
        let dir = crate::business::store::layout::project_dir(shared, project);
        let file: AgentsFile = super::load(shared, &super::agents_path(&dir))?;
        let id = file
            .agent_of_card(agent_id)
            .ok_or_else(|| CliError::NoAgentForRole {
                role: AgentRole::Execution.as_str().into(),
            })?;
        Ok(file
            .agents
            .into_iter()
            .find(|agent| agent.id == id && agent.archived_at.is_none()))
    }
}
