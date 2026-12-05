//! Registering, renaming, and deleting agents.

use super::*;
use std::num::NonZeroU32;
use std::path::Path;

/// A readable registry, including archived names that cards still reference. An unreadable one
/// reads as empty.
pub(crate) fn registered_agents(shared: &Path, project_dir: &Path) -> AgentsFile {
    load(shared, &agents_path(project_dir)).unwrap_or_default()
}

/// The first live agent with the execution role in a readable project registry: the agent that
/// runs a card that names none.
pub(crate) fn registered_execution_agent_id(shared: &Path, project_dir: &Path) -> Option<String> {
    resolve_agent_id_locked(shared, project_dir, None)
        .ok()
        .flatten()
}

/// The agent of a card: its own, or the first live agent with the execution role when it names
/// none ([`AgentsFile::first_with_role`]). `None` when it names none and no agent has the role.
pub(in crate::file_store::ops) fn resolve_agent_id_locked(
    shared: &Path,
    project_dir: &Path,
    stored: Option<&str>,
) -> Result<Option<String>, CliError> {
    if let Some(stored) = stored {
        return Ok(Some(stored.to_owned()));
    }
    let file: AgentsFile = load(shared, &agents_path(project_dir))?;
    Ok(file
        .first_with_role(AgentRole::Execution)
        .map(|agent| agent.id.clone()))
}

/// A card that enters Doing with an agent needs that agent to still be live: an archived agent
/// can never start it.
pub(in crate::file_store::ops) fn ensure_agent_live_locked(
    shared: &Path,
    project_dir: &Path,
    agent_id: &str,
) -> Result<(), CliError> {
    let agents: AgentsFile = load(shared, &agents_path(project_dir))?;
    let agent = find_agent(&agents, agent_id)?;
    if agent.archived_at.is_some() {
        return Err(CliError::AgentNotFound {
            agent: agent_id.into(),
        });
    }
    Ok(())
}

impl FileStore {
    /// Prepare the first agent, with both roles, for a board that has no live agent. A board that
    /// has one keeps its agents and answers its first agent with the execution role.
    pub fn prepare_first_agent(
        &self,
        project: &ProjectId,
        now: DateTime<Utc>,
    ) -> Result<String, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let language = self
            .explicit_language()
            .unwrap_or(crate::file_store::history_language::HistoryLanguage::English);
        new_task_agent_id_locked(shared, &dir, language, now)?.ok_or_else(|| {
            CliError::NoAgentForRole {
                role: AgentRole::Execution.as_str().into(),
            }
        })
    }

    /// Reads a live agent without preparing one or changing the registry.
    pub(crate) fn registered_agent(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<Option<AgentRecord>, CliError> {
        let shared = self.shared_dir();
        let dir = layout::project_dir(shared, project);
        let file: AgentsFile = load(shared, &agents_path(&dir))?;
        Ok(file
            .agents
            .into_iter()
            .find(|agent| agent.id == id && agent.archived_at.is_none()))
    }

    /// How many sessions an agent may run at once, with its name: the one place the limit is
    /// read, for the scheduler that claims a run and for the run state that says a run waits for
    /// a slot. An archived agent keeps its limit, so a run queued before it was archived still
    /// waits for a slot and then starts, and holds up no other run. `None` when the registry has
    /// no such agent.
    pub(crate) fn session_limit(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<Option<(String, NonZeroU32)>, CliError> {
        let shared = self.shared_dir();
        let dir = layout::project_dir(shared, project);
        let file: AgentsFile = load(shared, &agents_path(&dir))?;
        Ok(file
            .agents
            .into_iter()
            .find(|agent| agent.id == id)
            .map(|agent| (agent.name, agent.max_sessions)))
    }

    /// The project's agents, oldest first, archived ones last.
    pub fn list_agents(&self, project: &ProjectId) -> Result<Vec<AgentView>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut agents: AgentsFile = load(shared, &agents_path(&dir))?;
        // Older projects can have AI cards from before the agent registry existed. The
        // settings page lists the agents, so give such a project its first agent here under the
        // same project lock before returning the agent list.
        if agents
            .agents
            .iter()
            .all(|agent| agent.archived_at.is_some())
        {
            for id in reader::task_ids(&dir)? {
                let Ok(task) = reader::read_task_metadata_strict(shared, project, id) else {
                    continue;
                };
                if task.assignee == Assignee::Ai
                    && task.agent_id.is_none()
                    && task.archived_at.is_none()
                {
                    let language = self.explicit_language().unwrap_or_else(|| {
                        crate::file_store::history_language::HistoryLanguage::infer("", &task.title)
                    });
                    new_task_agent_id_locked(shared, &dir, language, Utc::now())?;
                    agents = load(shared, &agents_path(&dir))?;
                    break;
                }
            }
        }
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let mut views: Vec<AgentView> = agents
            .agents
            .iter()
            .map(|agent| view_of(agent, &connections))
            .collect();
        views.sort_by_key(|view| view.archived_at.is_some());
        Ok(views)
    }

    /// Register an agent: a name that no other live agent has, its roles, and optionally the
    /// tool that runs its tasks.
    pub fn register_agent(
        &self,
        project: &ProjectId,
        name: &str,
        roles: AgentRoles,
        tool: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<AgentView, CliError> {
        let name = check_text("name", name, MAX_AGENT_NAME_CHARS)?;
        let shared = self.shared_dir();
        let tool = tool.map(|t| check_tool(shared, t)).transpose()?;
        let (dir, _lock) = lock_project(shared, project)?;
        let mut file: AgentsFile = load(shared, &agents_path(&dir))?;
        ensure_name_free(&file, &name, None)?;
        let record = AgentRecord {
            id: format!("A-{}", file.next_agent_id),
            name,
            roles,
            max_sessions: default_session_limit(),
            tool,
            created_at: stamp(now),
            archived_at: None,
        };
        file.next_agent_id += 1;
        file.agents.push(record.clone());
        save_agents(shared, &dir, &file)?;
        Ok(view_of(&record, &ConnectionsFile::default()))
    }

    /// Rename an agent or change its roles or tool. The ID, and so every card's agent, stays. Any
    /// role can be taken from any agent.
    pub fn update_agent(
        &self,
        project: &ProjectId,
        id: &str,
        name: Option<&str>,
        roles: Option<AgentRoles>,
        tool: Option<&str>,
        max_sessions: Option<NonZeroU32>,
    ) -> Result<AgentView, CliError> {
        let name = name
            .map(|n| check_text("name", n, MAX_AGENT_NAME_CHARS))
            .transpose()?;
        let shared = self.shared_dir();
        let tool = tool.map(|t| check_tool(shared, t)).transpose()?;
        let (dir, _lock) = lock_project(shared, project)?;
        let mut file: AgentsFile = load(shared, &agents_path(&dir))?;
        find_agent(&file, id)?;
        if let Some(name) = &name {
            ensure_name_free(&file, name, Some(id))?;
        }
        let record = file
            .agents
            .iter_mut()
            .find(|agent| agent.id == id)
            .ok_or_else(|| CliError::AgentNotFound { agent: id.into() })?;
        if let Some(name) = name {
            record.name = name;
        }
        if let Some(roles) = roles {
            record.roles = roles;
        }
        if let Some(tool) = tool {
            record.tool = Some(tool);
        }
        if let Some(max_sessions) = max_sessions {
            record.max_sessions = max_sessions;
        }
        let record = record.clone();
        // Read the connections first so a malformed registry fails before the edit is saved.
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        save_agents(shared, &dir, &file)?;
        Ok(view_of(&record, &connections))
    }

    /// Delete (archive) an agent. It cannot have a Doing card or an active connection.
    pub fn archive_agent(
        &self,
        project: &ProjectId,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<AgentView, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut file: AgentsFile = load(shared, &agents_path(&dir))?;
        find_agent(&file, id)?;
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let busy = connections
            .connections
            .iter()
            .any(|c| is_agent_connection(c, id));
        // A task that cannot be read might be this agent's Doing card, so it stops the deletion.
        let mut holds_work = false;
        for task_id in reader::task_ids(&dir)? {
            let task = reader::read_task_strict(shared, project, task_id)?;
            holds_work |= task.agent_id.as_deref() == Some(id)
                && task.task_status == Column::Doing
                && task.archived_at.is_none();
        }
        if busy || holds_work {
            return Err(CliError::AgentInUse { agent: id.into() });
        }
        let record = file
            .agents
            .iter_mut()
            .find(|agent| agent.id == id)
            .ok_or_else(|| CliError::AgentNotFound { agent: id.into() })?;
        if record.archived_at.is_none() {
            record.archived_at = Some(stamp(now));
        }
        let record = record.clone();
        save_agents(shared, &dir, &file)?;
        Ok(view_of(&record, &connections))
    }
}

impl FileStore {
    /// The agent a session's secret works as. A secret that is not an active connection is an
    /// error, so a caller can fall back to the unscoped view.
    pub fn agent_scope(
        &self,
        project: &ProjectId,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<AgentScope, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let verified = verify_locked(shared, &dir, secret, stamp(now))?;
        // An orchestrator works as no agent, so it gets the unscoped view like a caller with no
        // connection.
        let agent = verified.agent_id.ok_or(CliError::NotConnected)?;
        Ok(AgentScope {
            agent,
            execution_agent: resolve_agent_id_locked(shared, &dir, None)?,
            cards: RunCards::of_run(verified.run.as_ref()),
        })
    }
}
