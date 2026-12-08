//! Continuing the planning run of a request: resume its session, or start a new one with the
//! earlier runs' log when another agent runs it or the session cannot be resumed; steer it with a
//! note; stop it. It is the same operation as resuming the run of a card, with the request as the
//! owner of the run (see `server::runs::session` for the card).

use crate::business::decisions::record::{DeliveryWay, MessageView};
use crate::business::store::bindings::resolve_project;
use crate::business::store::{FileStore, PlanningAgent};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::server::AppState;
use crate::server::runs::agent::provider_for_tool;
use crate::server::runs::blockers::{RunBlock, run_blocker};
use crate::server::runs::brief::plan_brief;
use crate::server::runs::log_notes::{self, LoggedNote};
use crate::server::runs::stop::stop_active;
use crate::server::runs::{RUN_START_LOCK, now_secs};
use crate::system::cleanup::{Ended, RunEnd};
use crate::system::scheduler::Provider;
use crate::system::{
    runs::RunOwner, runs::SavedSession, store::NewWork, store::RuntimeError, store::WorkId,
    store::WorkKind,
};

use super::brief::{continue_brief, earlier_work};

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

impl Note<'_> {
    /// Writes a person's note into the log of the run `work_id`, so the plan's log shows it.
    /// Answers are not a note: the question they answer shows them.
    fn record(self, state: &AppState, work_id: i64, way: DeliveryWay) {
        if let Note::Person(text) = self {
            let note = LoggedNote { text, id: None };
            log_notes::record(state, work_id, &[note], way);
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

/// What a continuation of a plan asks, to weigh against the plan's run as it stands.
struct Current<'a> {
    files: &'a FileStore,
    project: &'a ProjectId,
    request_id: &'a str,
    owner: &'a RunOwner,
    agent: Option<&'a str>,
    note: Option<Note<'a>>,
}

impl Current<'_> {
    /// Weighs the plan's run as it stands: a note for a live session is typed into it
    /// (`Some`), a run that cannot be continued now refuses, and a run that has to make way for
    /// the new one is stopped when `may_stop` allows; otherwise a new run can start (`None`).
    fn take(&self, state: &AppState, may_stop: bool) -> Result<Option<Continued>, ResumeError> {
        let run = state
            .runtime
            .store
            .board_run_state_of(self.project.as_str(), self.owner)?;
        let make_way = match (run.state, self.note) {
            ("running", Some(note)) => {
                if let Some(session) = &run.session
                    && state.runtime.live.is_live(session.work_id)
                    && self.agent.is_none()
                {
                    let name = resolve_project(self.files, self.project)
                        .map(|(name, _)| name)
                        .unwrap_or_else(|_| self.project.to_string());
                    let message = note.live(self.request_id, &name);
                    state
                        .runtime
                        .live
                        .send_user(session.work_id, &message)
                        .map_err(|e| ResumeError::Refused(e.to_string()))?;
                    note.record(state, session.work_id, DeliveryWay::Live);
                    return Ok(Some(Continued::Live));
                }
                true
            }
            ("running", None) if self.agent.is_some() => true,
            ("running", None) => return refused("The plan is running."),
            ("queued", _) if self.agent.is_none() => {
                return refused("The plan is already queued to run.");
            }
            _ => false,
        };
        if make_way && !may_stop {
            return refused("The plan has just started again; try again in a moment.");
        }
        if make_way && !stop_active(state, self.project, self.owner) {
            return refused("The plan did not leave after it was interrupted; try again.");
        }
        Ok(None)
    }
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
    // A run that has to make way is stopped before the lock that serializes every start: the
    // stop waits for the process to leave, and no other start waits behind it.
    let current = Current {
        files: &files,
        project,
        request_id,
        owner: &owner,
        agent,
        note,
    };
    if let Some(live) = current.take(state, true)? {
        return Ok(live);
    }
    let _guard = RUN_START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Another start may have queued or started the plan meanwhile.
    if let Some(live) = current.take(state, false)? {
        return Ok(live);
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
        && state
            .runtime
            .end_run(&files, WorkId(work), RunEnd::Replaced)?
            != Ended::Released
    {
        return refused("The plan is starting; try again in a moment.");
    }
    let saved = resumable(state, project, &owner, &agent_id, provider)?;
    // The note goes into the log of the run before this one, read before this one is made.
    let earlier = log_notes::latest_work(state, project, &owner);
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
    state.runtime.wake_worker();
    if let (Some(note), Some(earlier)) = (note, earlier) {
        let way = if saved.is_some() {
            DeliveryWay::Resume
        } else {
            DeliveryWay::Brief
        };
        note.record(state, earlier, way);
    }
    Ok(Continued::Run(item.id.0))
}
