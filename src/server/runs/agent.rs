//! The agent and provider that run a card: the card's own agent, or the one a person chose for
//! this run.

use std::path::Path;

use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::domain::{Assignee, ProjectId};
use crate::error::CliError;
use crate::system::scheduler::{ExternalId, Provider};

use super::start::{Refusal, StartError, refused};

/// Maps an agent's tool name to the Agent Board provider that runs it; `None` for no tool or an
/// unknown one.
pub(crate) fn provider_for_tool(shared: &Path, tool: Option<&str>) -> Option<Provider> {
    match tool? {
        "claude-code" => Some(Provider::ClaudeCode),
        "codex" => Some(Provider::Codex),
        other => {
            // An external provider counts only while it is registered.
            let slug = other.strip_prefix(crate::system::providers::TOOL_PREFIX)?;
            crate::system::providers::load_from(&crate::system::providers::path_near(shared))
                .providers
                .iter()
                .find(|p| p.id == slug)
                .map(|p| Provider::External(ExternalId::new(&p.id)))
        }
    }
}

/// The live agent and provider that will run `task`, or why it cannot run.
///
/// Shared by card starts and note-triggered resumes so both distinguish a missing execution role,
/// a deleted (archived) assignee, and a missing tool.
pub(crate) fn resolve_card_agent(
    files: &FileStore,
    project: &ProjectId,
    task: &TaskView,
) -> Result<(String, Provider), StartError> {
    if task.assignee != Assignee::Ai {
        return Err(refused(
            Refusal::NotAi,
            "This task is assigned to a person; assign it to an agent to run it.",
        ));
    }
    let agent = match files.execution_agent(project, task.agent_id.as_deref()) {
        Ok(Some(agent)) => agent,
        Ok(None) => {
            return Err(refused(
                Refusal::AgentDeleted,
                "This task's assigned agent was deleted; choose another agent for this task.",
            ));
        }
        Err(CliError::NoAgentForRole { .. }) => {
            return Err(refused(
                Refusal::NoAgentForRole,
                "No agent has the execution role; give an agent the execution role in settings.",
            ));
        }
        Err(error) => return Err(StartError::Cli(error)),
    };
    let provider =
        provider_for_tool(files.shared_dir(), agent.tool.as_deref()).ok_or_else(|| {
            refused(
                Refusal::NoTool,
                "This task has no agent with a tool set; choose a tool for its agent in settings.",
            )
        })?;
    Ok((agent.id, provider))
}

/// The live agent and provider that runs `task` when a person chose `chosen` for this run, or
/// the card's own agent without a choice. The chosen agent must be live, have the execution
/// role, and have a tool that can run; the reason of a refusal names what is missing.
pub(crate) fn resolve_run_agent(
    files: &FileStore,
    project: &ProjectId,
    task: &TaskView,
    chosen: Option<&str>,
) -> Result<(String, Provider), StartError> {
    let Some(id) = chosen else {
        return resolve_card_agent(files, project, task);
    };
    if task.assignee != Assignee::Ai {
        return Err(refused(
            Refusal::NotAi,
            "This task is assigned to a person; assign it to an agent to run it.",
        ));
    }
    let agent = files
        .registered_agent(project, id)
        .map_err(StartError::Cli)?
        .ok_or_else(|| refused(Refusal::AgentDeleted, format!("Agent {id} does not exist.")))?;
    if !agent
        .roles
        .has(crate::business::store::AgentRole::Execution)
    {
        return Err(refused(
            Refusal::NoAgentForRole,
            format!("Agent {id} does not have the execution role."),
        ));
    }
    let provider =
        provider_for_tool(files.shared_dir(), agent.tool.as_deref()).ok_or_else(|| {
            refused(
                Refusal::NoTool,
                format!("Agent {id} has no tool set; choose a tool for it in settings."),
            )
        })?;
    Ok((agent.id, provider))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_name_maps_to_its_provider() {
        let home = tempfile::tempdir().unwrap();
        let shared = home.path().join("shared");
        let documents = crate::foundation::database::documents::database_in(home.path());
        crate::foundation::database::documents::put_for_test(
            &documents,
            "providers",
            r#"[{"id":"example-agent","command":"x"}]"#,
        );
        assert_eq!(
            provider_for_tool(&shared, Some("claude-code")),
            Some(Provider::ClaudeCode)
        );
        assert_eq!(
            provider_for_tool(&shared, Some("codex")),
            Some(Provider::Codex)
        );
        let external = Provider::External(ExternalId::new("example-agent"));
        assert_eq!(
            provider_for_tool(&shared, Some("external:example-agent")),
            Some(external)
        );
        assert_eq!(provider_for_tool(&shared, Some("external:missing")), None);
        assert_eq!(provider_for_tool(&shared, Some("other")), None);
        assert_eq!(provider_for_tool(&shared, None), None);
    }
}
