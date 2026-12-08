//! The one enqueue every start of a card's run ends in. What is slow to work out (whether the
//! session publishes its work, which runs git, and what the earlier runs did, which reads their
//! logs and the worktree) comes first, in [`prepare_card_run`]: it writes nothing, so a start
//! calls it before the lock that serializes starts. [`enqueue_prepared`] then builds the first
//! message with the notes still waiting, registers the run in one transaction, and queues it.
//! Those notes are also written into the log of the run before it (see `log_notes`).

use crate::business::decisions::record::DeliveryWay;
use crate::business::store::FileStore;
use crate::server::AppState;
use crate::system::{
    runs::CardRunRecord, runs::RunOwner, store::NewWork, store::RuntimeError, store::WorkId,
    store::WorkKind,
};

use super::brief::{Finish, continue_brief, run_brief};
use super::log_notes::LoggedNote;
use super::notes::pending_notes;
use super::now_secs;
use super::publish::{Publish, publish_mode};
use super::session::{BriefInput, CardRun, FreshCause, SessionChoice, earlier_work};

/// What a card's run starts with that is slow to work out.
pub(crate) struct PreparedRun {
    publish: Publish,
    /// What the earlier runs did, for a new session that cannot resume theirs.
    handoff: Option<String>,
    /// What a resumed session starts again with if the saved session cannot be resumed.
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
    let prepared = prepare_card_run(state, run, choice);
    enqueue_prepared(state, run, choice, prepared, None)
}

/// Works out what is slow for the card's run: whether its session publishes its work, and what
/// the earlier runs did when the session is new because the agent changed or the resume failed,
/// or when a resumed session may have to start again. Nothing is written.
pub(crate) fn prepare_card_run(
    state: &AppState,
    run: &CardRun<'_>,
    choice: &SessionChoice,
) -> PreparedRun {
    let files = FileStore::open(&state.shared);
    let publish = publish_mode(
        &crate::system::mode::data_dir_of(&state.shared),
        run.workspace,
        run.provider,
    );
    let earlier = match choice {
        // If the saved session cannot be resumed, the new session the retry opens starts with
        // the work of the earlier runs (see the scheduler's `with_resume_fallback`).
        SessionChoice::Resume(_) => true,
        SessionChoice::Fresh(Some(FreshCause::AgentChanged { .. } | FreshCause::ResumeFailed)) => {
            run.brief.is_none()
        }
        SessionChoice::Fresh(_) => false,
    };
    let earlier = if earlier {
        earlier_work(state, &files, run)
    } else {
        None
    };
    let (handoff, fallback) = match choice {
        SessionChoice::Resume(_) => (None, earlier),
        SessionChoice::Fresh(_) => (earlier, None),
    };
    PreparedRun {
        publish,
        handoff,
        fallback,
    }
}

/// Builds the first message with the notes that wait now, registers the run in one transaction
/// of the run database (so a failure leaves no work item without its card), records the notes
/// delivered and the reasons in the card's history, and queues the run. `replaces` is the run of
/// the card that waits to start and gives way to this one, in the same transaction: when the
/// registration fails, it still waits.
pub(crate) fn enqueue_prepared(
    state: &AppState,
    run: &CardRun<'_>,
    choice: &SessionChoice,
    prepared: PreparedRun,
    replaces: Option<WorkId>,
) -> Result<WorkId, RuntimeError> {
    let PreparedRun {
        publish,
        handoff,
        fallback,
    } = prepared;
    // A card's run keeps no agent of its own: it starts as the card's agent, read from the card
    // when it starts. A run of another agent than the card's (one the board hands over to
    // recover, or one a person chose, which the card takes only once the run is registered) keeps
    // its agent, and so does an epic's run, which has no card.
    let files = FileStore::open(&state.shared);
    let card_agent = if crate::system::runs::is_run_key(run.task_id) {
        None
    } else {
        files.agent_of_card(run.project, run.task_id).ok().flatten()
    };
    let kept_agent = (card_agent.as_deref() != Some(run.agent_id)).then_some(run.agent_id);
    let pending = pending_notes(&files, run.project, run.task_id);
    let texts: Vec<String> = pending.iter().map(|n| n.body.clone()).collect();
    let resume = match choice {
        SessionChoice::Resume(saved) => Some((saved.provider.as_str(), saved.native_id.as_str())),
        SessionChoice::Fresh(_) => None,
    };
    let way = if resume.is_some() {
        DeliveryWay::Resume
    } else {
        DeliveryWay::Brief
    };
    let brief = match run.brief {
        Some(build) => build(&BriefInput {
            resume: resume.is_some(),
            notes: &texts,
            publish,
        }),
        None if resume.is_some() => continue_brief(
            run.task_id,
            run.title,
            run.description,
            &texts,
            run.project_name,
            Finish::for_publish(publish),
        ),
        None => run_brief(
            run.task_id,
            run.title,
            run.description,
            &texts,
            handoff.as_deref(),
            run.project_name,
            Finish::for_publish(publish),
        ),
    };
    let brief = match run.note {
        Some(note) => format!("{}\n\n{brief}", note.agent.trim_end()),
        None => brief,
    };
    let brief = crate::content_language::with_instruction(&state.shared, brief);
    // The notes go into the log of the run before this one, read before this one is registered.
    let earlier = (!pending.is_empty())
        .then(|| super::log_notes::latest_work(state, run.project, &RunOwner::Card(run.task_id)))
        .flatten();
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
        kept_agent,
        brief: brief.as_bytes(),
        authorized_by: "human",
        now: now_secs(),
        resume,
        forced: run.forced,
        replaces,
    })?;
    if let Some(earlier) = fallback {
        let _ = state.runtime.store.set_resume_fallback(work, &earlier);
    }
    super::notes::mark_delivered(&files, run.project, &pending, way);
    if let Some(earlier) = earlier {
        let logged: Vec<LoggedNote<'_>> = pending
            .iter()
            .map(|n| LoggedNote {
                text: &n.body,
                id: Some(&n.id),
            })
            .collect();
        super::log_notes::record(state, earlier, &logged, way);
    }
    // A note that says why a new session starts (an agent switch) is the one history line.
    let explained = run.note.is_some_and(|note| note.replaces_fresh);
    if let (SessionChoice::Fresh(Some(cause)), false) = (choice, explained) {
        // The run starts either way; a card that cannot take a note keeps its history as is.
        files.note_board_history(
            run.project,
            run.task_id,
            &cause.english(),
            &cause.japanese(),
            crate::clock::now(),
        );
    }
    // A note without a history line (the answers a resume carries, whose acceptance is its record)
    // adds none.
    if let Some(note) = run.note.filter(|note| !note.english.is_empty()) {
        files.note_board_history(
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
