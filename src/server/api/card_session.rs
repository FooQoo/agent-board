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
use crate::rap::scheduler::Provider;
use crate::rap::{NewWork, RapError, SavedSession, WorkId, WorkKind};
use crate::server::AppState;

use super::notes::pending_notes;
use super::rap::now_secs;

/// The name a provider has in `rap.db`.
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

/// Why a card that ran before starts a new session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FreshCause {
    /// The earlier runs never reported a session id.
    NotSaved,
    /// The saved session belongs to another agent (or provider) than the one that runs now;
    /// `saved` and `now` name them for the card's history.
    AgentChanged { saved: String, now: String },
    /// The last resume of the saved session failed.
    ResumeFailed,
}

impl FreshCause {
    pub(crate) fn english(&self) -> String {
        match self {
            FreshCause::NotSaved => {
                "The earlier run saved no session, so this run starts a new session.".to_owned()
            }
            FreshCause::AgentChanged { saved, now } => format!(
                "The saved session belongs to {saved}, but this run uses {now}, so this run starts a new session in the same worktree, with what the earlier runs did in its first message."
            ),
            FreshCause::ResumeFailed => {
                "The saved session could not be resumed, so this run starts a new session with what the earlier runs did in its first message."
                    .to_owned()
            }
        }
    }

    pub(crate) fn japanese(&self) -> String {
        match self {
            FreshCause::NotSaved => {
                "前の実行はセッションを保存していなかったため、新しいセッションで始めます。"
                    .to_owned()
            }
            FreshCause::AgentChanged { saved, now } => format!(
                "保存されたセッションは {saved} のものですが、今回の実行は {now} を使うため、同じ worktree で新しいセッションを始め、前回までの作業を最初の指示に含めます。"
            ),
            FreshCause::ResumeFailed => {
                "保存されたセッションを再開できなかったため、前回までの作業を最初の指示に含めて、新しいセッションで始めます。"
                    .to_owned()
            }
        }
    }
}

/// The session the next run of the card uses when `agent_id`, with `provider`, runs it. The
/// saved session is resumed only by the agent that ran it.
pub(crate) fn choose_session(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    provider: Provider,
    agent_id: &str,
) -> Result<SessionChoice, RapError> {
    let store = &state.rap.store;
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
    pub publish: super::run_publish::Publish,
}

/// Builds the first message of a run instead of the card's own brief.
pub(crate) type BriefFn<'a> = &'a dyn Fn(&BriefInput<'_>) -> String;

/// What a card's run needs from the card.
pub(crate) struct CardRun<'a> {
    pub project: &'a ProjectId,
    pub project_name: &'a str,
    pub workspace: &'a Path,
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
    let log_dir = crate::mode::data_dir_of(&state.shared).join("rap-logs");
    super::run_log::handoff::handoff(&super::run_log::handoff::HandoffSource {
        store: &state.rap.store,
        log_dir: &log_dir,
        project: run.project.as_str(),
        task_id: run.task_id,
        workspace: run.workspace,
        history: &history,
    })
}

/// Register the card's run in `rap.db` as an authorized direct execution, with the session
/// `choice` picked, and queue it. Every note still waiting goes into the first message and is
/// recorded delivered. A new session that was not expected to be new is explained in the
/// card's history.
pub(crate) fn enqueue_card_run(
    state: &AppState,
    run: &CardRun<'_>,
    choice: &SessionChoice,
) -> Result<WorkId, RapError> {
    let item = state.rap.store.create_work(NewWork {
        project_id: run.project.as_str(),
        workspace: run.workspace,
        kind: WorkKind::Task,
        parent_epic_id: None,
        title: run.title,
        rank: run.rank,
    })?;
    state
        .rap
        .scheduler
        .configure_agent_work(item.id, run.provider, false, Some(run.agent_id))?;
    let files = FileStore::open(&state.shared);
    let pending = pending_notes(&files, run.project, run.task_id);
    let texts: Vec<String> = pending.iter().map(|n| n.body.clone()).collect();
    let publish = super::run_publish::publish_mode(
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
            let finish = super::run_brief::Finish::for_publish(publish);
            match choice {
                SessionChoice::Resume(_) => (
                    super::run_brief::continue_brief(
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
                        super::run_brief::run_brief(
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
    let contract = state.rap.store.authorize_direct_execution(
        item.id,
        brief.as_bytes(),
        "human",
        now_secs(),
    )?;
    if let SessionChoice::Resume(saved) = choice {
        state.rap.store.seed_resume_session(
            item.id,
            contract.id,
            &saved.provider,
            &saved.native_id,
        )?;
    }
    state
        .rap
        .store
        .link_board_run(item.id, run.project.as_str(), run.task_id)?;
    if resume && let Some(earlier) = earlier_work(state, &files, run) {
        // If the saved session cannot be resumed, the new session the retry opens starts with
        // the work of the earlier runs (see the scheduler's `with_resume_fallback`).
        let _ = state.rap.store.set_resume_fallback(item.id, &earlier);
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
    state.rap.enqueue_manual_run(item.id);
    state
        .rap
        .notify("direct_authorized", Some(item.id), Some(item.version));
    Ok(item.id)
}
