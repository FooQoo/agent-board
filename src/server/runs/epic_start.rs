//! Starting an epic's run: the one agent its cards share takes them all, the epic gets one worktree
//! of its own, and one session starts in it with the brief of the run. The run belongs to the
//! epic: it goes by the epic's run key, so a card that is done or moved does not touch it, and a
//! stopped run continues in the same worktree and the same saved session whichever cards are left.

use crate::business::decisions::record::DeliveryWay;
use crate::business::store::FileStore;
use crate::business::store::bindings::resolve_project;
use crate::business::store::validate::EpicId;
use crate::clock::now;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::server::AppState;
use crate::server::epic_run::brief::{CardLine, Plan, brief};
use crate::server::epic_run::collect::collect;
use crate::server::epic_run::facts::{Agent, Facts, gather};
use crate::server::epic_run::progress::render;
use crate::system::runs::state::overlay_tasks;
use crate::system::scheduler::Provider;
use crate::system::{runs::RunOwner, store::RuntimeError};

use super::RUN_START_LOCK;
use super::agent::provider_for_tool;
use super::blockers::{RunBlock, duplicate_run_blocker, run_blocker};
use super::enqueue::enqueue_card_run;
use super::log_notes::{self, LoggedNote};
use super::resume_note::{Recovery, Stop, build as resume_note};
use super::session::{CardRun, SessionChoice, choose_session};
use super::workspace::card_workspace;

/// Why the epic's run did not start.
#[derive(Debug)]
pub(crate) enum StartFail {
    Cli(CliError),
    Runtime(RuntimeError),
    /// The epic cannot run now; the reason is for the person.
    Refused(String),
}

impl From<CliError> for StartFail {
    fn from(error: CliError) -> Self {
        StartFail::Cli(error)
    }
}

impl From<RuntimeError> for StartFail {
    fn from(error: RuntimeError) -> Self {
        StartFail::Runtime(error)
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
    /// Set when the board itself starts the run again (see `recovery`): why, and how the earlier
    /// run stopped, which is told to the agent before the first message.
    pub recovery: Option<(&'a Recovery, &'a Stop<'a>)>,
}

/// What a start did.
#[derive(Debug)]
pub(crate) enum Started {
    /// The note was typed into the live session.
    Live,
    /// A run was queued.
    Run,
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
                .default_agent_of(project, None)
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
    let store = &state.runtime.store;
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
        && state.runtime.live.is_live(session.work_id)
    {
        let message = format!(
            "The user sent a note for epic {}. Follow it as you go on.\n\n{}",
            epic.as_str(),
            text.trim()
        );
        state
            .runtime
            .live
            .send_user(session.work_id, &message)
            .map_err(|e| refused(e.to_string()))?;
        let logged = LoggedNote { text, id: None };
        log_notes::record(state, session.work_id, &[logged], DeliveryWay::Live);
        return Ok(Started::Live);
    }
    for id in &remaining {
        if let Some(reason) = duplicate_run_blocker(state, project, *id) {
            return Err(refused(format!("Card {id}: {reason}")));
        }
    }
    let (project_name, repo) = resolve_project(&files, project)?;
    let workspace =
        card_workspace(state, project, key, &facts.name, &repo).map_err(|e| refused(e.reason))?;
    // What the instruction says is read before the lock: git, `gh`, and the logs can be slow, and
    // another start must not wait behind them.
    let choice = choose_session(state, project, key, provider, &agent_id)?;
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
    let resume = ask
        .recovery
        .and_then(|(recovery, stop)| resume_note(stop, provider, Some(recovery)));
    let _guard = RUN_START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    // Only a start that passed every check changes the cards. The agent does every card of the run, so the session's connection may write them. Giving
    // one card the agent gives it every open card of the epic.
    for id in &remaining {
        if crate::system::runs::state::view::task(&files, project, *id)?
            .agent_id
            .as_deref()
            != Some(agent_id.as_str())
        {
            files
                .assign_task_agent(project, *id, Some(&agent_id), &overlay_tasks, now())
                .map_err(|error| match error {
                    CliError::EpicCardRunning { id } => refused(format!("Card {id} is running.")),
                    error => StartFail::Cli(error),
                })?;
        }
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
        progress: &progress,
        note: ask.note,
        codex: provider == Provider::Codex,
    };
    let build = |input: &super::session::BriefInput<'_>| brief(&plan, input);
    // A note goes into the log of the epic's run before this one, read before this one is made.
    let earlier = ask
        .note
        .and_then(|_| log_notes::latest_work(state, project, &owner));
    let title = format!("Epic {}: {}", epic.as_str(), facts.name);
    let rank = crate::system::runs::state::view::task(&files, project, first)?.position;
    enqueue_card_run(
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
            note: resume.as_ref(),
            forced: false,
        },
        &choice,
    )?;
    if let (Some(text), Some(earlier)) = (ask.note, earlier) {
        let way = if matches!(choice, SessionChoice::Resume(_)) {
            DeliveryWay::Resume
        } else {
            DeliveryWay::Brief
        };
        log_notes::record(state, earlier, &[LoggedNote { text, id: None }], way);
    }
    if let Some(note) = &resume {
        // The run is the epic's, which has no history of its own: its first open card says it.
        files.note_board_history(
            project,
            first,
            &note.english,
            &note.japanese,
            crate::clock::now(),
        );
    }
    Ok(Started::Run)
}
