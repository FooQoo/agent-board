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

use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::file_store::qa::DeliveryWay;
use crate::runtime::scheduler::Provider;
use crate::runtime::{CardRunRecord, NewWork, RuntimeError, SavedSession, WorkId, WorkKind};
use crate::server::AppState;

use super::notes::pending_notes;
use super::now_secs;
use fresh_cause::FreshCause;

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
}

/// What the card's earlier runs did, for a new session of another provider: their
/// conversation, the worktree, and the card's recent history. `None` when nothing could be
/// read; the new session then starts from the card alone.
fn earlier_work(state: &AppState, files: &FileStore, run: &CardRun<'_>) -> Option<String> {
    let history = files
        .task(run.project, run.task_id)
        .map(|task| task.history)
        .unwrap_or_default();
    let log_dir = crate::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
    crate::server::api::run_log::handoff::handoff(
        &crate::server::api::run_log::handoff::HandoffSource {
            store: &state.runtime.store,
            log_dir: &log_dir,
            project: run.project.as_str(),
            owner: crate::runtime::RunOwner::of_key(run.task_id),
            workspace: run.workspace,
            history: &history,
        },
    )
}

/// A card's run with everything it needs worked out, ready to be registered: what is left can
/// fail only in the run database.
pub(crate) struct PreparedRun {
    files: FileStore,
    kept_agent: Option<String>,
    pending: Vec<crate::file_store::qa::RequestView>,
    way: DeliveryWay,
    brief: String,
    fallback: Option<String>,
}

/// Register the card's run in `agboard.db` as an authorized direct execution, with the session
/// `choice` picked, and queue it. Every note still waiting goes into the first message and is
/// recorded delivered. A new session that was not expected to be new is explained in the
/// card's history.
pub(crate) fn enqueue_card_run(
    state: &AppState,
    run: &CardRun<'_>,
    choice: &SessionChoice,
) -> Result<WorkId, RuntimeError> {
    let prepared = prepare_card_run(state, run, choice)?;
    enqueue_prepared(state, run, choice, prepared)
}

/// Works out what the card's run starts with: the agent it keeps, the notes it delivers, and its
/// first message. Nothing is written, so a start can still give up after it.
pub(crate) fn prepare_card_run(
    state: &AppState,
    run: &CardRun<'_>,
    choice: &SessionChoice,
) -> Result<PreparedRun, RuntimeError> {
    // The work item's own checks, before anything changes for the run.
    if !run.workspace.is_dir() {
        return Err(RuntimeError::InvalidInput(
            "workspace must be a UTF-8 directory",
        ));
    }
    // A card's run keeps no agent of its own: it starts as the card's agent, read from the card
    // when it starts. A run of another agent than the card's (one the board hands over to
    // recover, or one a person chose that could not become the card's) keeps its agent, and so
    // does an epic's run, which has no card.
    let files = FileStore::open(&state.shared);
    let card_agent = if crate::runtime::is_run_key(run.task_id) {
        None
    } else {
        files.agent_of_card(run.project, run.task_id).ok().flatten()
    };
    let kept_agent = (card_agent.as_deref() != Some(run.agent_id)).then(|| run.agent_id.to_owned());
    let pending = pending_notes(&files, run.project, run.task_id);
    let texts: Vec<String> = pending.iter().map(|n| n.body.clone()).collect();
    let publish = super::publish::publish_mode(
        &crate::mode::data_dir_of(&state.shared),
        run.workspace,
        run.provider,
    );
    let resume = matches!(choice, SessionChoice::Resume(_));
    let (brief, way) = match (run.brief, choice) {
        (Some(build), _) => (
            build(&BriefInput {
                resume,
                notes: &texts,
                publish,
            }),
            if resume {
                DeliveryWay::Resume
            } else {
                DeliveryWay::Brief
            },
        ),
        (None, choice) => {
            let finish = super::brief::Finish::for_publish(publish);
            match choice {
                SessionChoice::Resume(_) => (
                    super::brief::continue_brief(
                        run.task_id,
                        run.title,
                        run.description,
                        &texts,
                        run.project_name,
                        finish,
                    ),
                    DeliveryWay::Resume,
                ),
                SessionChoice::Fresh(cause) => {
                    let handoff = match cause {
                        Some(FreshCause::AgentChanged { .. } | FreshCause::ResumeFailed) => {
                            earlier_work(state, &files, run)
                        }
                        _ => None,
                    };
                    (
                        super::brief::run_brief(
                            run.task_id,
                            run.title,
                            run.description,
                            &texts,
                            handoff.as_deref(),
                            run.project_name,
                            finish,
                        ),
                        DeliveryWay::Brief,
                    )
                }
            }
        }
    };
    let brief = match run.note {
        Some(note) => format!("{}\n\n{brief}", note.agent.trim_end()),
        None => brief,
    };
    let brief = crate::content_language::with_instruction(&state.shared, brief);
    // If the saved session cannot be resumed, the new session the retry opens starts with the
    // work of the earlier runs (see the scheduler's `with_resume_fallback`).
    let fallback = if resume {
        earlier_work(state, &files, run)
    } else {
        None
    };
    Ok(PreparedRun {
        files,
        kept_agent,
        pending,
        way,
        brief,
        fallback,
    })
}

/// Registers the prepared run in one transaction of the run database, so a failure leaves no
/// work item without its card, then records the notes delivered and the reasons in the card's
/// history, and queues the run.
pub(crate) fn enqueue_prepared(
    state: &AppState,
    run: &CardRun<'_>,
    choice: &SessionChoice,
    prepared: PreparedRun,
) -> Result<WorkId, RuntimeError> {
    let PreparedRun {
        files,
        kept_agent,
        pending,
        way,
        brief,
        fallback,
    } = prepared;
    let resume = match choice {
        SessionChoice::Resume(saved) => Some((saved.provider.as_str(), saved.native_id.as_str())),
        SessionChoice::Fresh(_) => None,
    };
    let work = state.runtime.store.register_card_run(&CardRunRecord {
        work: NewWork {
            project_id: run.project.as_str(),
            workspace: run.workspace,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: run.title,
            rank: run.rank,
        },
        task_id: run.task_id,
        provider: run.provider,
        kept_agent: kept_agent.as_deref(),
        brief: brief.as_bytes(),
        authorized_by: "human",
        now: now_secs(),
        resume,
    })?;
    if let Some(earlier) = fallback {
        let _ = state.runtime.store.set_resume_fallback(work, &earlier);
    }
    for note in &pending {
        let _ = files.mark_note_delivered(run.project, &note.id, way, crate::clock::now());
    }
    // A note that says why a new session starts (an agent switch) is the one history line.
    let explained = run.note.is_some_and(|note| note.replaces_fresh);
    if let (SessionChoice::Fresh(Some(cause)), false) = (choice, explained) {
        // The run starts either way; a card that cannot take a note keeps its history as is.
        let _ = files.add_localized_history(
            run.project,
            run.task_id,
            &cause.english(),
            &cause.japanese(),
            crate::clock::now(),
        );
    }
    if let Some(note) = run.note {
        let _ = files.add_localized_history(
            run.project,
            run.task_id,
            &note.english,
            &note.japanese,
            crate::clock::now(),
        );
    }
    state.runtime.enqueue_manual_run(work);
    state.runtime.wake_worker();
    Ok(work)
}
