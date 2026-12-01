//! Starting an epic's run: the one agent its cards share takes them all, the epic gets one worktree,
//! and one parent session starts in it with the brief of the run. The card whose run holds the
//! session (the anchor) is the last card still to do, so its worktree outlives every other card.

use super::brief::{CardLine, Mode, Plan, brief};
use super::facts::{Agent, Facts, gather};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::file_store::validate::EpicId;
use crate::rap::scheduler::Provider;
use crate::rap::{RapError, WorkId};
use crate::server::AppState;
use crate::server::api::card_session::{CardRun, SessionChoice, choose_session, enqueue_card_run};
use crate::server::api::card_workspace::card_workspace;
use crate::server::api::rap_bridge::{
    RUN_NOW_LOCK, RunBlock, duplicate_run_blocker, provider_for_tool, run_blocker,
};

/// Why the epic's run did not start.
#[derive(Debug)]
pub(crate) enum StartFail {
    Cli(CliError),
    Rap(RapError),
    /// The epic cannot run now; the reason is for the person.
    Refused(String),
}

impl From<CliError> for StartFail {
    fn from(error: CliError) -> Self {
        StartFail::Cli(error)
    }
}

impl From<RapError> for StartFail {
    fn from(error: RapError) -> Self {
        StartFail::Rap(error)
    }
}

fn refused(reason: impl Into<String>) -> StartFail {
    StartFail::Refused(reason.into())
}

/// The agent that runs the epic. The epic has none of its own: its open cards share one (a
/// change of one card's agent changes them all), and the run takes it from the cards it still has
/// to do. While one of them has no agent, the first live agent with the execution role runs the
/// epic, and the start gives it every card.
pub(crate) struct EpicAgent {
    pub(crate) agent: Agent,
    pub(crate) id: Option<String>,
    pub(crate) tool: Option<String>,
}

/// The agent the cards the run still has to do share: `None` when there are none, or when one of
/// them has no agent yet.
pub(crate) fn cards_agent(facts: &Facts) -> Option<String> {
    let remaining = facts.remaining();
    let mut agents = remaining.iter().map(|id| facts.cards[id].agent_id.clone());
    let first = agents.next()??;
    agents.all(|agent| agent.is_some()).then_some(first)
}

/// The epic's agent and the tool it runs with.
pub(crate) fn epic_agent(
    files: &FileStore,
    project: &ProjectId,
    facts: &Facts,
) -> Result<EpicAgent, CliError> {
    let agents = files.list_agents(project)?;
    let agent_id = cards_agent(facts);
    let agent_id = agent_id.as_deref();
    let found = match agent_id {
        Some(id) => agents
            .iter()
            .find(|agent| agent.id == id && agent.archived_at.is_none()),
        None => {
            let first = files
                .first_agent_with_role(project, crate::file_store::AgentRole::Execution)
                .and_then(|first| agents.iter().find(|agent| agent.id == first));
            let Some(first) = first else {
                return Ok(EpicAgent {
                    agent: Agent::None,
                    id: None,
                    tool: None,
                });
            };
            Some(first)
        }
    };
    let id = found
        .map(|agent| agent.id.clone())
        .or_else(|| agent_id.map(str::to_owned));
    Ok(match found.and_then(|agent| agent.tool.clone()) {
        Some(tool) => EpicAgent {
            agent: Agent::Ready,
            id,
            tool: Some(tool),
        },
        None => EpicAgent {
            agent: Agent::Unusable,
            id,
            tool: None,
        },
    })
}

/// How a session of this provider gets the epic's cards done. Claude Code and Codex start one
/// subagent for each card (Codex needs `multi_agent_v2`, which the board turns on when the
/// session starts); any other tool does the cards itself, one after another, and says why.
pub(crate) fn mode_for(provider: Provider) -> Mode {
    match provider {
        Provider::ClaudeCode => Mode::Subagents { codex: false },
        Provider::Codex => Mode::Subagents { codex: true },
        Provider::External(_) => Mode::Sequential {
            reason: "the agent's tool cannot start subagents, which only Claude Code and Codex do."
                .to_owned(),
        },
    }
}

/// The card whose run holds the parent session: the one the epic ran with before while it is
/// still to do, else the last card still to do.
pub(crate) fn pick_anchor(facts: &Facts, stored: Option<i64>) -> Option<i64> {
    let remaining = facts.remaining();
    stored
        .filter(|id| remaining.contains(id))
        .or_else(|| remaining.last().copied())
}

/// Start the run of the epic, or continue its saved parent session.
pub(crate) fn start(
    state: &AppState,
    project: &ProjectId,
    epic: &EpicId,
) -> Result<WorkId, StartFail> {
    let files = FileStore::open(&state.shared);
    let facts = gather(&files, project, epic)?;
    let row = state.rap.store.epic_run(project.as_str(), epic.as_str())?;
    let EpicAgent { agent, id, tool } = epic_agent(&files, project, &facts)?;
    let (agent_id, tool) = match (agent, id, tool) {
        (Agent::Ready, Some(id), Some(tool)) => (id, tool),
        (Agent::None, ..) => {
            return Err(refused(
                "No agent can run this epic; give its cards an agent, or give an agent the execution role.",
            ));
        }
        _ => {
            return Err(refused(
                "The agent of the epic's cards has no tool; choose a tool for it in settings.",
            ));
        }
    };
    let provider: Provider = provider_for_tool(files.shared_dir(), Some(&tool))
        .ok_or_else(|| refused("The agent of the epic's cards has no tool this board can run."))?;
    let remaining = facts.remaining();
    let Some(anchor) = pick_anchor(&facts, row.and_then(|row| row.anchor_task_id)) else {
        return Err(refused("No card of this epic is left to run."));
    };
    for id in &remaining {
        if let Some(reason) = duplicate_run_blocker(state, project, *id) {
            return Err(refused(format!("Card {id}: {reason}")));
        }
    }
    // The agent does every card of the run, so the session's connection may write them. Giving
    // one card the agent gives it every open card of the epic.
    for id in &remaining {
        if files.task(project, *id)?.agent_id.as_deref() != Some(agent_id.as_str()) {
            files
                .assign_task_agent(project, *id, Some(&agent_id), crate::clock::now())
                .map_err(|error| match error {
                    CliError::EpicCardRunning { id } => refused(format!("Card {id} is running.")),
                    error => StartFail::Cli(error),
                })?;
        }
    }
    let (project_name, repo) = resolve_project(&files, project)?;
    let workspace = card_workspace(state, &files, project, anchor, &facts.name, &repo)
        .map_err(|e| refused(e.reason))?;
    let _guard = RUN_NOW_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(reason) = duplicate_run_blocker(state, project, anchor) {
        return Err(refused(reason));
    }
    match run_blocker(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        crate::clock::now().timestamp(),
    ) {
        // A busy slot or workspace only delays the run: it shows as queued.
        Some(RunBlock::Busy(_)) | None => {}
        Some(RunBlock::Refused(reason)) => return Err(refused(reason)),
    }
    let choice = choose_session(state, project, anchor, provider)?;
    if let (Mode::Sequential { reason }, SessionChoice::Fresh(_)) = (mode_for(provider), &choice) {
        // The person sees why the epic runs card by card in one session.
        let _ = files.add_localized_history(
            project,
            anchor,
            &format!("The epic runs card by card in one session: {reason}"),
            "このエピックは、1 つのセッションでカードを順に進めます。サブエージェントを使えないツールのためです。",
            crate::clock::now(),
        );
    }
    let lines: Vec<CardLine> = remaining
        .iter()
        .map(|id| CardLine {
            id: *id,
            title: facts.cards[id].title.clone(),
        })
        .collect();
    let plan = Plan {
        project: &project_name,
        epic_id: epic.as_str(),
        epic_name: &facts.name,
        epic_body: &facts.body,
        cards: &lines,
        anchor,
        mode: mode_for(provider),
    };
    let build = |input: &crate::server::api::card_session::BriefInput<'_>| brief(&plan, input);
    let title = format!("Epic {}: {}", epic.as_str(), facts.name);
    let rank = files.task(project, anchor)?.position;
    state.rap.store.set_epic_run_anchor(
        project.as_str(),
        epic.as_str(),
        anchor,
        crate::clock::now().timestamp(),
    )?;
    Ok(enqueue_card_run(
        state,
        &CardRun {
            project,
            project_name: &project_name,
            workspace: &workspace,
            task_id: anchor,
            title: &title,
            description: "",
            rank,
            provider,
            agent_id: &agent_id,
            epic_id: Some(epic.as_str()),
            brief: Some(&build),
        },
        &choice,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rap::scheduler::ExternalId;

    #[test]
    fn claude_code_and_codex_use_subagents_and_any_other_tool_falls_back_with_a_reason() {
        assert_eq!(
            mode_for(Provider::ClaudeCode),
            Mode::Subagents { codex: false }
        );
        assert_eq!(mode_for(Provider::Codex), Mode::Subagents { codex: true });
        let Mode::Sequential { reason } = mode_for(Provider::External(ExternalId::new("x"))) else {
            panic!("an external tool starts no subagents");
        };
        assert!(reason.contains("cannot start subagents"), "{reason}");
    }
}
