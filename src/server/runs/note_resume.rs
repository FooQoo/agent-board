//! Delivering the notes of a card that is not running by starting its next run at once. The
//! run picks its session by the same rule as "Run now" (see `session`): it resumes the
//! saved session, or starts a new one with the reason in the card's history. It is refused
//! while another run of the card is queued or running, while a paused run reserves the workspace, and
//! when the assignee has no tool. A card in the Backlog or Done, or archived, starts no run: its
//! notes wait for its next run. So does a card of a planned epic, which runs in its epic's run,
//! unless its latest run was one a person had started alone (`start::alone`).

use crate::business::store::FileStore;
use crate::business::store::bindings::resolve_project;
use crate::domain::{Assignee, ProjectId, RunState};
use crate::server::AppState;
use crate::system::scheduler::Provider;
use crate::system::store::WorkId;

use super::agent::resolve_card_agent;
use super::blockers::{RunBlock, duplicate_run_blocker, lane_blocker, run_blocker};
use super::enqueue::enqueue_card_run;
use super::notes::pending_notes;
use super::resume_note::ResumeNote;
use super::session::{CardRun, choose_session};
use super::start::{Refusal, StartError};
use super::workspace::card_workspace;
use super::{RUN_START_LOCK, now_secs};

/// What delivering by a new run needs, found before the note is stored.
pub(crate) struct ResumePlan {
    provider: Provider,
    agent_id: String,
}

/// Why a note-triggered resume could not start.
pub(crate) struct ResumeRefusal {
    pub code: Option<&'static str>,
    pub reason: String,
}

impl ResumeRefusal {
    fn plain(reason: impl Into<String>) -> Self {
        Self {
            code: None,
            reason: reason.into(),
        }
    }
}

/// Whether a note for the card is delivered by starting its next run, and if so whether that
/// can happen now. `Ok(None)` means another way delivers it: the card is running (a live
/// session or the hook), is a person's card, or has no saved session (the first instruction
/// or the hook). `Err(refusal)` means a run would start but cannot, and says why.
pub(crate) fn plan(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
) -> Result<Option<ResumePlan>, ResumeRefusal> {
    let task = crate::system::runs::state::view::task(files, project, task_id)
        .map_err(|e| ResumeRefusal::plain(e.to_string()))?;
    // A card that cannot run where it is (the Backlog, Done, or archived) keeps the note for its
    // next run.
    if task.agent_status == RunState::Running
        || task.assignee != Assignee::Ai
        || lane_blocker(&task).is_some()
    {
        return Ok(None);
    }
    let saved = state
        .runtime
        .store
        .board_saved_session(project.as_str(), task_id)
        .map_err(|e| ResumeRefusal::plain(e.to_string()))?;
    if saved.is_none() {
        return Ok(None);
    }
    // A card of a planned epic runs in its epic's run: a note starts no run of the card alone,
    // and waits for the card's next run. Only a run a person had started alone is continued.
    let standing = super::start::alone::standing(state, project, task_id, task.epic_id.as_deref())
        .map_err(|e| ResumeRefusal::plain(e.to_string()))?;
    if let super::start::alone::Standing::EpicRun(_) = standing {
        return Ok(None);
    }
    let (agent_id, provider) = match resolve_card_agent(files, project, &task) {
        Ok(resolved) => resolved,
        Err(StartError::Refused {
            kind: Refusal::NoAgentForRole,
            reason,
        }) => {
            return Err(ResumeRefusal {
                code: Some("no_agent_for_role"),
                reason,
            });
        }
        Err(StartError::Refused { reason, .. }) => return Err(ResumeRefusal::plain(reason)),
        Err(StartError::Cli(error)) => return Err(ResumeRefusal::plain(error.to_string())),
        Err(StartError::Runtime(error)) => return Err(ResumeRefusal::plain(error.to_string())),
    };
    let (_, repo) =
        resolve_project(files, project).map_err(|e| ResumeRefusal::plain(e.to_string()))?;
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(ResumeRefusal::plain(reason));
    }
    // The saved session continues in the card's own worktree, the one it started in.
    let workspace = card_workspace(state, project, task_id, &task.title, &repo)
        .map_err(ResumeRefusal::plain)?;
    if let Some(RunBlock::Refused(reason)) = run_blocker(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        now_secs(),
    ) {
        return Err(ResumeRefusal::plain(reason));
    }
    Ok(Some(ResumePlan { provider, agent_id }))
}

/// Start the card's next run with every pending note of the card, and record them delivered.
/// The checks of [`plan`] are repeated under the lock that serializes runs, so two notes
/// sent together start one run. Returns the new work item, or why nothing started.
pub(crate) fn deliver(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    plan: ResumePlan,
) -> Result<WorkId, String> {
    start_resume(state, files, project, task_id, plan, None)
}

/// [`deliver`] with `note` put before the first message, for the answers a person gave (see
/// `run_answers`): they need no pending note to start the run.
pub(crate) fn start_resume(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    plan: ResumePlan,
    note: Option<&ResumeNote>,
) -> Result<WorkId, String> {
    let _guard = RUN_START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if note.is_none() && pending_notes(files, project, task_id).is_empty() {
        return Err("The notes were delivered already.".to_owned());
    }
    let (project_name, repo) = resolve_project(files, project).map_err(|e| e.to_string())?;
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(reason);
    }
    let task = crate::system::runs::state::view::task(files, project, task_id)
        .map_err(|e| e.to_string())?;
    if let Some(reason) = lane_blocker(&task) {
        return Err(reason.to_owned());
    }
    let workspace = card_workspace(state, project, task_id, &task.title, &repo)?;
    if let Some(RunBlock::Refused(reason)) = run_blocker(
        state,
        &workspace,
        plan.provider,
        (project, &plan.agent_id),
        now_secs(),
    ) {
        return Err(reason);
    }
    let choice = choose_session(state, project, task_id, plan.provider, &plan.agent_id)
        .map_err(|e| e.to_string())?;
    enqueue_card_run(
        state,
        &CardRun {
            project,
            project_name: &project_name,
            workspace: &workspace,
            task_id,
            title: &task.title,
            description: &task.description,
            rank: task.position,
            provider: plan.provider,
            agent_id: &plan.agent_id,
            brief: None,
            note,
            forced: false,
        },
        &choice,
    )
    .map_err(|e| e.to_string())
    .inspect(|_| {
        // A person's note took the card up again: what the board counted against it starts over.
        crate::server::recovery::person_acted(state, project, task_id);
    })
}
