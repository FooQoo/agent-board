//! The one rule for which provider session a card's run uses, whatever starts it: "Run now",
//! a queued run, the epic series, a request's implementation, or a note to a stopped card.
//!
//! A card whose earlier run left a session of the same agent resumes it, and its first
//! message asks the agent to continue toward the acceptance conditions, with the card as it
//! is now and its unread notes. Otherwise the run starts a new session with the full brief,
//! and when a session was expected the card's history says why it was not resumed. When the
//! agent changed, or the saved session could not be resumed, the brief also carries what the
//! earlier runs did (see `run_log/handoff.rs`), since no session can be taken over by
//! another agent.

use std::path::Path;

use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::scheduler::Provider;
use crate::system::{runs::SavedSession, store::RuntimeError};

pub(super) use fresh_cause::FreshCause;

mod fresh_cause;

/// The name a provider has in `agboard.db`.
pub(super) fn provider_name(provider: Provider) -> &'static str {
    provider.as_str()
}

/// Which session a card's next run uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SessionChoice {
    /// Resume the session the card's earlier run left.
    Resume(SavedSession),
    /// Start a new session; `Some` says why the earlier session is not resumed.
    Fresh(Option<FreshCause>),
}

/// The session the next run of the card uses when `agent_id`, with `provider`, runs it. The
/// saved session is resumed only by the agent that ran it.
pub(crate) fn choose_session(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    provider: Provider,
    agent_id: &str,
) -> Result<SessionChoice, RuntimeError> {
    let store = &state.runtime.store;
    let Some(saved) = store.board_saved_session(project.as_str(), task_id)? else {
        let cause = store
            .board_card_has_run(project.as_str(), task_id)?
            .then_some(FreshCause::NotSaved);
        return Ok(SessionChoice::Fresh(cause));
    };
    if saved.provider != provider_name(provider) {
        return Ok(SessionChoice::Fresh(Some(FreshCause::AgentChanged {
            saved: saved.provider,
            now: provider_name(provider).to_owned(),
        })));
    }
    if let Some(saved_agent) = saved.agent_id.as_deref().filter(|id| *id != agent_id) {
        return Ok(SessionChoice::Fresh(Some(FreshCause::AgentChanged {
            saved: saved_agent.to_owned(),
            now: agent_id.to_owned(),
        })));
    }
    // A resume that failed forgets its own session's id, so a saved session older than the
    // failed run is the one that could not be resumed. One that run reported later is new.
    if store
        .board_resume_failure(project.as_str(), task_id)?
        .is_some_and(|failed| saved.work_id < failed)
    {
        return Ok(SessionChoice::Fresh(Some(FreshCause::ResumeFailed)));
    }
    Ok(SessionChoice::Resume(saved))
}

/// What the first message of an epic's parent session is built from.
pub(crate) struct BriefInput<'a> {
    /// The session resumes the saved one: the message continues it.
    pub resume: bool,
    /// The notes of the user that wait in the card's inbox, oldest first.
    pub notes: &'a [String],
    /// How far the session publishes its work when it is done.
    pub publish: super::publish::Publish,
}

/// Builds the first message of a run instead of the card's own brief.
pub(crate) type BriefFn<'a> = &'a dyn Fn(&BriefInput<'_>) -> String;

/// What a card's run needs from the card.
pub(crate) struct CardRun<'a> {
    pub project: &'a ProjectId,
    pub project_name: &'a str,
    pub workspace: &'a Path,
    /// The card's number, or the key of an epic's run (negative).
    pub task_id: i64,
    pub title: &'a str,
    pub description: &'a str,
    pub rank: i64,
    pub provider: Provider,
    pub agent_id: &'a str,
    /// The first message, when it is not the card's own brief (an epic's parent session).
    pub brief: Option<BriefFn<'a>>,
    /// Why the earlier run stopped, put before the first message and into the card's history.
    pub note: Option<&'a super::resume_note::ResumeNote>,
    /// A person explicitly had this card of a planned epic started alone (`--force`).
    pub forced: bool,
}

/// What the card's earlier runs did, for a new session of another provider: their
/// conversation, the worktree, and the card's recent history. `None` when nothing could be
/// read; the new session then starts from the card alone.
pub(super) fn earlier_work(
    state: &AppState,
    files: &FileStore,
    run: &CardRun<'_>,
) -> Option<String> {
    let history = files
        .task(run.project, run.task_id)
        .map(|task| task.history)
        .unwrap_or_default();
    let log_dir = crate::system::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
    crate::server::api::run_log::handoff::handoff(
        &crate::server::api::run_log::handoff::HandoffSource {
            store: &state.runtime.store,
            log_dir: &log_dir,
            project: run.project.as_str(),
            owner: crate::system::runs::RunOwner::of_key(run.task_id),
            workspace: run.workspace,
            history: &history,
        },
    )
}
