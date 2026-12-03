//! Continuing the planning run of a request: resume its session, or start a new one with the
//! earlier runs' log when another agent runs it or the session cannot be resumed; steer it with a
//! note; stop it. It is the same operation as resuming the run of a card, with the request as the
//! owner of the run (see `card_session` for the card).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::bindings::resolve_project;
use crate::file_store::qa::MessageView;
use crate::file_store::{FileStore, PlanningAgent};
use crate::runtime::scheduler::process::STOP_GRACE;
use crate::runtime::scheduler::{Provider, stop_run};
use crate::runtime::{NewWork, RunOwner, RuntimeError, SavedSession, WorkId, WorkKind};
use crate::server::AppState;
use crate::server::api::run_brief::plan_brief;
use crate::server::api::runtime::now_secs;
use crate::server::api::runtime_bridge::{RunBlock, provider_for_tool, run_blocker};

use super::brief::{continue_brief, earlier_work};

/// Serializes the checks and the start of the runs that continue a plan.
static RESUME_LOCK: Mutex<()> = Mutex::new(());

/// Why a plan was not continued.
#[derive(Debug)]
pub(crate) enum ResumeError {
    /// The plan cannot continue now; the reason is for the person.
    Refused(String),
    Cli(CliError),
    Runtime(RuntimeError),
}

impl From<CliError> for ResumeError {
    fn from(error: CliError) -> Self {
        ResumeError::Cli(error)
    }
}

impl From<RuntimeError> for ResumeError {
    fn from(error: RuntimeError) -> Self {
        ResumeError::Runtime(error)
    }
}

fn refused<T>(reason: impl Into<String>) -> Result<T, ResumeError> {
    Err(ResumeError::Refused(reason.into()))
}

/// What the person gives a plan that continues.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Note<'a> {
    /// A note the person wrote for the plan.
    Person(&'a str),
    /// The answers to questions the planning session asked, as [`super::super::plan_answers`]
    /// writes them.
    Answers(&'a str),
}

impl Note<'_> {
    /// The message typed into a live session.
    fn live(self, request_id: &str, project: &str) -> String {
        match self {
            Note::Person(text) => format!(
                "The person sent a note for the plan of request {request_id}. Follow it as you continue.\n\n{text}"
            ),
            Note::Answers(text) => format!(
                "The person answered questions you asked for the plan of request {request_id}. Check what is on the board already (`agboard --project \"{project}\" epic ls` and `agboard --project \"{project}\" ls`), then continue the plan with these answers.\n\n{text}"
            ),
        }
    }
}

/// What continuing did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Continued {
    /// The note was typed into the live session.
    Live,
    /// A run was queued: its work item.
    Run(i64),
}

/// The agent that continues the plan and the provider of its tool: the one a person chose, or
/// the agent of the last run, or the first with the planning role.
fn plan_agent(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    chosen: Option<&str>,
    owner: &RunOwner,
) -> Result<(String, Provider), ResumeError> {
    let last = state
        .runtime
        .store
        .latest_run_agent_of(project.as_str(), owner)?;
    let (agent_id, tool) = match chosen.map(str::to_owned).or(last) {
        Some(id) => {
            let Some(agent) = files.registered_agent(project, &id)? else {
                return refused(format!("Agent {id} does not exist."));
            };
            (agent.id, agent.tool)
        }
        None => match files.planning_agent(project) {
            Ok(PlanningAgent::Ready { agent_id, tool }) => (agent_id, Some(tool)),
            Ok(PlanningAgent::NoTool { agent_id }) => (agent_id, None),
            Err(CliError::NoAgentForRole { .. }) => {
                return refused(
                    "No agent has the planning role; give an agent the planning role in settings.",
                );
            }
            Err(error) => return Err(error.into()),
        },
    };
    match provider_for_tool(&state.shared, tool.as_deref()) {
        Some(provider) => Ok((agent_id, provider)),
        None => refused(format!(
            "Agent {agent_id} has no tool set; choose a tool for it in settings."
        )),
    }
}

/// The saved planning session when `agent` can resume it: it ran the session, with the same
/// provider.
fn resumable(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
    agent: &str,
    provider: Provider,
) -> Result<Option<SavedSession>, RuntimeError> {
    let saved = state
        .runtime
        .store
        .board_saved_session_of(project.as_str(), owner)?;
    Ok(saved.filter(|saved| {
        saved.provider == provider.as_str()
            && saved.agent_id.as_deref().is_none_or(|id| id == agent)
    }))
}

/// Stops the live process of the owner's active planning run. The stop is recorded first, so its
/// end is read as a stop; returns whether the run no longer holds a slot.
pub(crate) fn stop_active(state: &AppState, project: &ProjectId, owner: &RunOwner) -> bool {
    let store = &state.runtime.store;
    let Ok(session) = store.board_run_session_of(project.as_str(), owner, None) else {
        return false;
    };
    let Some(session) = session else {
        return true;
    };
    let (Some(pid), Some(fingerprint)) = (session.pid, session.fingerprint.clone()) else {
        return false;
    };
    let work = WorkId(session.work_id);
    let _ = store.request_board_run_stop(work, now_secs());
    if !stop_run(&state.runtime.live, work.0, pid, &fingerprint, STOP_GRACE) {
        return false;
    }
    state.runtime.notify("run_stopped", Some(work), None);
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match store.board_run_state_of(project.as_str(), owner) {
            Ok(run) if run.state == "running" => std::thread::sleep(Duration::from_millis(100)),
            _ => return true,
        }
    }
    false
}

/// Continues the planning run of `request_id`, with `agent` when a person chose one, and with
/// `note`, a message from the person, when there is one. A run that is going takes the note live
/// when it can, and is otherwise stopped and resumed with it.
pub(crate) fn continue_plan(
    state: &AppState,
    project: &ProjectId,
    request_id: &str,
    agent: Option<&str>,
    note: Option<Note<'_>>,
) -> Result<Continued, ResumeError> {
    let files = FileStore::open(&state.shared);
    let MessageView::Request(request) = files.message(project, request_id)? else {
        return refused("Only a request has a plan.");
    };
    let owner = RunOwner::Request(request_id.to_owned());
    let store = &state.runtime.store;
    let Some(plan) = store.request_plan_run(project.as_str(), request_id)? else {
        return refused("This request has not started a plan.");
    };
    let _guard = RESUME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let run = store.board_run_state_of(project.as_str(), &owner)?;
    match (run.state, note) {
        ("running", Some(note)) => {
            if let Some(session) = &run.session
                && state.runtime.live.is_live(session.work_id)
                && agent.is_none()
            {
                let name = resolve_project(&files, project)
                    .map(|(name, _)| name)
                    .unwrap_or_else(|_| project.to_string());
                let message = note.live(request_id, &name);
                state
                    .runtime
                    .live
                    .send_user(session.work_id, &message)
                    .map_err(|e| ResumeError::Refused(e.to_string()))?;
                return Ok(Continued::Live);
            }
            if !stop_active(state, project, &owner) {
                return refused("The plan did not leave after it was interrupted; try again.");
            }
        }
        ("running", None) if agent.is_some() => {
            if !stop_active(state, project, &owner) {
                return refused("The plan did not leave after it was interrupted; try again.");
            }
        }
        ("running", None) => return refused("The plan is running."),
        ("queued", _) if agent.is_none() => return refused("The plan is already queued to run."),
        _ => {}
    }
    let (agent_id, provider) = plan_agent(state, &files, project, agent, &owner)?;
    let (name, workspace) = resolve_project(&files, project)?;
    if let Some(RunBlock::Refused(reason)) = run_blocker(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        now_secs(),
    ) {
        return refused(reason);
    }
    // A plan that waits to start gives way to the agent chosen for it.
    if let Ok(waiting) = store.board_run_state_of(project.as_str(), &owner)
        && let (true, Some(work)) = (waiting.state == "queued", waiting.work_id)
    {
        store.cancel_failed_board_run(work)?;
    }
    let saved = resumable(state, project, &owner, &agent_id, provider)?;
    let base = crate::content_language::with_instruction(
        &state.shared,
        plan_brief(&name, request_id, &request.body, plan.implement),
    );
    let brief = continue_brief(
        state, project, &owner, &workspace, &saved, request_id, &name, note, &base,
    );
    let title = format!("Plan request {request_id}");
    let item = store.create_work(NewWork {
        project_id: project.as_str(),
        workspace: &workspace,
        kind: WorkKind::Task,
        parent_epic_id: None,
        title: &title,
        rank: 0,
    })?;
    store.link_request_rerun(item.id, project.as_str(), request_id, &brief)?;
    files.restart_request_plan(project, request_id)?;
    state
        .runtime
        .scheduler
        .configure_agent_work(item.id, provider, true, Some(&agent_id))?;
    if let Some(saved) = &saved {
        store.seed_planning_session(item.id, &saved.provider, &saved.native_id)?;
        // If the adapter cannot reopen the saved session, the new one starts with the earlier work.
        if let Some(earlier) = earlier_work(state, project, &owner, &workspace) {
            let _ = store.set_resume_fallback(item.id, &earlier);
        }
    }
    state.runtime.enqueue_manual_run(item.id);
    state
        .runtime
        .notify("planning_started", Some(item.id), Some(item.version));
    Ok(Continued::Run(item.id.0))
}
