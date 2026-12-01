//! Starting an epic's run: the one agent its cards share takes them all, the epic gets one worktree
//! of its own, and one session starts in it with the brief of the run. The run belongs to the
//! epic: it goes by the epic's run key, so a card that is done or moved does not touch it, and a
//! stopped run continues in the same worktree and the same saved session whichever cards are left.

use super::brief::{CardLine, Mode, Plan, brief};
use super::collect::collect;
use super::facts::{Agent, Facts, gather};
use super::progress::render;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::file_store::validate::EpicId;
use crate::rap::scheduler::Provider;
use crate::rap::{RapError, RunOwner, WorkId};
use crate::server::AppState;
use crate::server::api::card_session::{CardRun, SessionChoice, choose_session, enqueue_card_run};
use crate::server::api::card_workspace::card_workspace;
use crate::server::api::rap_bridge::{
    RUN_NOW_LOCK, RunBlock, duplicate_run_blocker, provider_for_tool, run_blocker,
};
use crate::server::api::resume_note::ResumeNote;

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

/// What a person asks along with the start of the epic's run.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Ask<'a> {
    /// The agent that runs the epic from now on, when it is not the one its cards have.
    pub agent: Option<&'a str>,
    /// A message for the agent: typed into the live session, or put before the first message of
    /// the next run.
    pub note: Option<&'a str>,
}

/// What a start did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Started {
    /// The note was typed into the live session.
    Live,
    /// A run was queued: its work item.
    Run(WorkId),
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

/// The epic's agent and the tool it runs with: the one a person `chose`, else the one its cards
/// share.
pub(crate) fn epic_agent(
    files: &FileStore,
    project: &ProjectId,
    facts: &Facts,
    chose: Option<&str>,
) -> Result<EpicAgent, CliError> {
    let agents = files.list_agents(project)?;
    let agent_id = chose.map(str::to_owned).or_else(|| cards_agent(facts));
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

/// The message a person's note becomes at the head of the next run.
fn note_of(text: &str) -> ResumeNote {
    ResumeNote {
        agent: format!("## A note from the user\n\n{}\n", text.trim()),
        english: "A note from the user went with the run.".to_owned(),
        japanese: "利用者のメモを添えて実行しました。".to_owned(),
        replaces_fresh: false,
    }
}

/// Start the run of the epic, or continue its saved session, or hand a note to the live one.
pub(crate) fn start(
    state: &AppState,
    project: &ProjectId,
    epic: &EpicId,
    ask: Ask<'_>,
) -> Result<Started, StartFail> {
    let files = FileStore::open(&state.shared);
    let facts = gather(&files, project, epic)?;
    let EpicAgent { agent, id, tool } = epic_agent(&files, project, &facts, ask.agent)?;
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
    let Some(&first) = remaining.first() else {
        return Err(refused("No card of this epic is left to run."));
    };
    let store = &state.rap.store;
    let key = store.epic_run_key(
        project.as_str(),
        epic.as_str(),
        crate::clock::now().timestamp(),
    )?;
    let owner = RunOwner::Epic(key);
    let run = store.board_run_state_of(project.as_str(), &owner)?;
    if run.state == "running"
        && let (Some(text), Some(session)) = (ask.note, &run.session)
        && ask.agent.is_none()
        && state.rap.live.is_live(session.work_id)
    {
        let message = format!(
            "The user sent a note for epic {}. Follow it as you go on.\n\n{}",
            epic.as_str(),
            text.trim()
        );
        state
            .rap
            .live
            .send_user(session.work_id, &message)
            .map_err(|e| refused(e.to_string()))?;
        return Ok(Started::Live);
    }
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
    let workspace = card_workspace(state, &files, project, key, &facts.name, &repo)
        .map_err(|e| refused(e.reason))?;
    let _guard = RUN_NOW_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(reason) = duplicate_run_blocker(state, project, key) {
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
    let choice = choose_session(state, project, key, provider, &agent_id)?;
    let lines: Vec<CardLine> = remaining
        .iter()
        .map(|id| CardLine {
            id: *id,
            title: facts.cards[id].title.clone(),
        })
        .collect();
    // A session that does not know the earlier runs is told what they did; a resumed one is not.
    let new_session = !matches!(choice, SessionChoice::Resume(_));
    let progress = render(&collect(
        state,
        project,
        &facts,
        key,
        &workspace,
        new_session,
    ));
    let plan = Plan {
        project: &project_name,
        epic_id: epic.as_str(),
        epic_name: &facts.name,
        epic_body: &facts.body,
        cards: &lines,
        progress: &progress,
        mode: mode_for(provider),
    };
    let build = |input: &crate::server::api::card_session::BriefInput<'_>| brief(&plan, input);
    let title = format!("Epic {}: {}", epic.as_str(), facts.name);
    let rank = files.task(project, first)?.position;
    let note = ask.note.map(note_of);
    Ok(Started::Run(enqueue_card_run(
        state,
        &CardRun {
            project,
            project_name: &project_name,
            workspace: &workspace,
            task_id: key,
            title: &title,
            description: "",
            rank,
            provider,
            agent_id: &agent_id,
            brief: Some(&build),
            note: note.as_ref(),
        },
        &choice,
    )?))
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

    #[test]
    fn a_note_goes_before_the_first_message_in_the_users_words() {
        let note = note_of("  Use the new API.  ");
        assert!(
            note.agent
                .starts_with("## A note from the user\n\nUse the new API.")
        );
    }
}
