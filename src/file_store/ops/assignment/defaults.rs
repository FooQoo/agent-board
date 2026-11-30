//! The planning and execution roles of agents, and the default agent of each role.

use super::*;

/// Refuse a role change that would take a role away from the agent that is its default.
pub(super) fn ensure_defaults_keep_roles(
    file: &AgentsFile,
    id: &str,
    roles: AgentRoles,
) -> Result<(), CliError> {
    let defaults = &file.default_agents;
    let lost = |default: &Option<String>, kept: bool| default.as_deref() == Some(id) && !kept;
    if lost(&defaults.planning, roles.planning) {
        return Err(CliError::InvalidValue {
            field: "roles".into(),
            reason: "The planning default cannot lose the planning role; make another agent the planning default first.".into(),
        });
    }
    if lost(&defaults.execution, roles.execution) {
        return Err(CliError::InvalidValue {
            field: "roles".into(),
            reason: "The execution default cannot lose the execution role; make another agent the execution default first.".into(),
        });
    }
    Ok(())
}

/// A live agent that has a role becomes that role's default when the role has none yet.
pub(super) fn fill_defaults(file: &mut AgentsFile, id: &str) {
    let Some(roles) = file
        .agents
        .iter()
        .find(|agent| agent.id == id && agent.archived_at.is_none())
        .map(|agent| agent.roles)
    else {
        return;
    };
    if roles.planning && file.planning_default().is_none() {
        file.default_agents.planning = Some(id.to_owned());
    }
    if roles.execution && file.execution_default().is_none() {
        file.default_agents.execution = Some(id.to_owned());
    }
}

impl FileStore {
    /// Choose the default agent of either role, or both. Each must be a live agent that has the
    /// role. Returns every agent, since the change moves the mark from one agent to another.
    pub fn set_default_agents(
        &self,
        project: &ProjectId,
        planning: Option<&str>,
        execution: Option<&str>,
    ) -> Result<Vec<AgentView>, CliError> {
        {
            let shared = self.shared_dir();
            let (dir, _lock) = lock_project(shared, project)?;
            let mut file: AgentsFile = load(shared, &agents_path(&dir))?;
            let check = |id: &str, role: &str, has: fn(AgentRoles) -> bool| {
                let agent = find_agent(&file, id)?;
                if agent.archived_at.is_some() {
                    return Err(CliError::AgentNotFound { agent: id.into() });
                }
                if !has(agent.roles) {
                    return Err(CliError::InvalidValue {
                        field: role.into(),
                        reason: format!(
                            "Only an agent with the {role} role can be the {role} default."
                        ),
                    });
                }
                Ok(())
            };
            if let Some(id) = planning {
                check(id, "planning", |roles| roles.planning)?;
            }
            if let Some(id) = execution {
                check(id, "execution", |roles| roles.execution)?;
            }
            if let Some(id) = planning {
                file.default_agents.planning = Some(id.to_owned());
            }
            if let Some(id) = execution {
                file.default_agents.execution = Some(id.to_owned());
            }
            save(shared, &agents_path(&dir), &file)?;
        }
        self.list_agents(project)
    }
}
