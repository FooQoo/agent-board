//! Delivering the notes of an AI card that is not running, with no question to the person who
//! sent them. A card that has not run from the board yet and waits in the Backlog or Todo is still
//! a plan: the note starts the planning agent, which revises the card (`NoteRoute::Plan`, see
//! `server::api::notes::plan`). Any other card starts its next run at once. The run picks its
//! session by the same rule as "Run now" (see `session`): it resumes the saved session, or starts
//! a new one, whose first instruction carries the notes. It is refused while another run of the
//! card is queued or running, while a paused run reserves the workspace, and when the card has no
//! agent that can run it. A card of a planned epic starts no run of its own, since it runs in its
//! epic's run, in the epic's order, unless its latest run was one a person had started alone
//! (`start::alone`): it keeps the note for its next run, and the person is told why ([`Held`]).
//! A card that is Done or archived takes no note at all.

use crate::business::store::FileStore;
use crate::business::store::bindings::resolve_project;
use crate::domain::{Assignee, Column, ProjectId, RunState};
use crate::server::AppState;
use crate::system::scheduler::Provider;
use crate::system::store::WorkId;

use super::agent::resolve_card_agent;
use super::blockers::{RunBlock, duplicate_run_blocker, lane_blocker, run_blocker};
use super::enqueue::enqueue_card_run;
use super::notes::pending_notes;
use super::resume_note::ResumeNote;
use super::session::{CardRun, SessionChoice, choose_session};
use super::start::{Refusal, StartError};
use super::workspace::card_workspace;
use super::{RUN_START_LOCK, now_secs};

/// How a note for a card reaches its agent, found before the note is stored.
pub(crate) enum NoteRoute {
    /// Another way delivers it: the card is running (a live session or the hook), or is a
    /// person's card. A card that is Done or archived refuses the note when it is stored.
    Elsewhere,
    /// The note starts the card's next run now.
    Run(ResumePlan),
    /// The card has not run from the board yet and waits in the Backlog or Todo: the note starts
    /// a session of the planning agent that revises the card, and the card's own agent is not
    /// started (see `server::api::notes::plan`).
    Plan,
    /// The card keeps the note for its next run, which the board does not start now.
    Held(Held),
}

/// Why the board kept a note without starting the card's run, in both languages: the person
/// who sent it is told, and the card's history says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    pub english: String,
    pub japanese: String,
}

impl Held {
    /// The card's agent could not be started, for `reason` (the board's English reason).
    fn not_started(reason: &str) -> Self {
        Self {
            english: format!(
                "The board could not start this card's agent: {reason} The note waits for the card's next run."
            ),
            japanese: format!(
                "このカードのエージェントを起動できませんでした: {reason} この依頼は、カードの次の実行で渡します。"
            ),
        }
    }

    /// A card of the planned epic `epic`, which runs in the epic's run; `before` is the card
    /// before it in the epic's order that is not done yet, if any.
    fn epic_run(epic: &str, before: Option<i64>) -> Self {
        match before {
            Some(id) => Self {
                english: format!(
                    "This card runs in the run of its epic {epic}, and card #{id} before it is not done, so the board did not start its agent. The note goes to the agent when the epic's run reaches this card."
                ),
                japanese: format!(
                    "このカードはエピック {epic} の実行で順に進めるカードで、前のカード #{id} が終わっていないため、エージェントを起動していません。エピックの実行がこのカードに来たときに、この依頼を渡します。"
                ),
            },
            None => Self {
                english: format!(
                    "This card runs in the run of its epic {epic}, so the board did not start its agent alone. The note goes to the agent when the epic's run reaches this card."
                ),
                japanese: format!(
                    "このカードはエピック {epic} の実行で進めるカードのため、単独ではエージェントを起動していません。エピックの実行がこのカードに来たときに、この依頼を渡します。"
                ),
            },
        }
    }

    /// The reason in the language the board writes in.
    pub(crate) fn in_lang(&self, lang: crate::foundation::lang::Lang) -> &str {
        lang.pick(&self.english, &self.japanese)
    }
}

/// What delivering by a new run needs, found before the note is stored.
pub(crate) struct ResumePlan {
    provider: Provider,
    agent_id: String,
}

/// The run a note started: its work item, and whether it resumed a saved session or started
/// the card's agent in a new one.
pub(crate) struct Started {
    pub work: WorkId,
    pub resumed: bool,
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

/// How a note for the card reaches its agent (see [`NoteRoute`]). `Err(refusal)` means a run
/// would start but cannot, and says why: the note is then not stored, so the person can fix
/// the cause and send it again.
pub(crate) fn plan(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
) -> Result<NoteRoute, ResumeRefusal> {
    let task = crate::system::runs::state::view::task(files, project, task_id)
        .map_err(|e| ResumeRefusal::plain(e.to_string()))?;
    if task.agent_status == RunState::Running || task.assignee != Assignee::Ai {
        return Ok(NoteRoute::Elsewhere);
    }
    // A card that has not started is still a plan: the planning agent revises it. A card in the
    // Backlog has never started (only such a card can go back there), and runs only once a
    // person sends it to Todo.
    if task.archived_at.is_none() {
        let plan = match task.task_status {
            Column::Backlog => true,
            Column::Todo => !state
                .runtime
                .store
                .board_card_has_run(project.as_str(), task_id)
                .map_err(|e| ResumeRefusal::plain(e.to_string()))?,
            Column::Doing | Column::Done => false,
        };
        if plan {
            return Ok(NoteRoute::Plan);
        }
    }
    // Done or archived: storing the note refuses it.
    if lane_blocker(&task).is_some() {
        return Ok(NoteRoute::Elsewhere);
    }
    // A card of a planned epic runs in its epic's run, in the epic's order: a note starts no run
    // of the card alone. Only a run a person had started alone is continued.
    let standing = super::start::alone::standing(state, project, task_id, task.epic_id.as_deref())
        .map_err(|e| ResumeRefusal::plain(e.to_string()))?;
    if let super::start::alone::Standing::EpicRun(epic) = standing {
        let before = crate::server::epic_order::order_blocker(files, project, task_id)
            .ok()
            .flatten();
        return Ok(NoteRoute::Held(Held::epic_run(&epic, before)));
    }
    // A stopped session that cannot be resumed refuses the note before it is stored, so the person
    // can fix the cause and send it again. A card with no saved session keeps the note for its next
    // run, and the person is told why the board could not start it.
    let saved = state
        .runtime
        .store
        .board_saved_session(project.as_str(), task_id)
        .map_err(|e| ResumeRefusal::plain(e.to_string()))?
        .is_some();
    let refuse = |code: Option<&'static str>, reason: String| {
        if saved {
            Err(ResumeRefusal { code, reason })
        } else {
            Ok(NoteRoute::Held(Held::not_started(&reason)))
        }
    };
    let (agent_id, provider) = match resolve_card_agent(files, project, &task) {
        Ok(resolved) => resolved,
        Err(StartError::Refused {
            kind: Refusal::NoAgentForRole,
            reason,
        }) => return refuse(Some("no_agent_for_role"), reason),
        Err(StartError::Refused { reason, .. }) => return refuse(None, reason),
        Err(StartError::Cli(error)) => return refuse(None, error.to_string()),
        Err(StartError::Runtime(error)) => return refuse(None, error.to_string()),
    };
    let (_, repo) =
        resolve_project(files, project).map_err(|e| ResumeRefusal::plain(e.to_string()))?;
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return refuse(None, reason);
    }
    // The saved session continues in the card's own worktree, the one it started in.
    let workspace = match card_workspace(state, project, task_id, &task.title, &repo) {
        Ok(workspace) => workspace,
        Err(error) => return refuse(None, error.reason),
    };
    if let Some(RunBlock::Refused(reason)) = run_blocker(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        now_secs(),
    ) {
        return refuse(None, reason);
    }
    Ok(NoteRoute::Run(ResumePlan { provider, agent_id }))
}

/// Records in the card's history that the board kept the note without starting the run.
pub(crate) fn record_held(files: &FileStore, project: &ProjectId, task_id: i64, held: &Held) {
    files.note_board_history(
        project,
        task_id,
        &held.english,
        &held.japanese,
        crate::clock::now(),
    );
}

/// Start the card's next run with every pending note of the card, and record them delivered.
/// The checks of [`plan`] are repeated under the lock that serializes runs, so two notes
/// sent together start one run. The card's history says the board started the run for the
/// note. Returns the new run, or why nothing started.
pub(crate) fn deliver(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    plan: ResumePlan,
) -> Result<Started, String> {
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
) -> Result<Started, String> {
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
    let resumed = matches!(choice, SessionChoice::Resume(_));
    let work = enqueue_card_run(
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
    .map_err(|e| e.to_string())?;
    // A person's note took the card up again: what the board counted against it starts over.
    crate::server::recovery::person_acted(state, project, task_id);
    // The answers of `run_answers` have their own history line, written when they are accepted.
    if note.is_some() {
        return Ok(Started { work, resumed });
    }
    let (english, japanese) = if resumed {
        (
            "A note arrived while the card was stopped, so the board resumed its agent's session to deliver it.",
            "カードが止まっている間に依頼が届いたため、ボードがエージェントのセッションを再開して渡しました。",
        )
    } else {
        (
            "A note arrived while the card was not running, so the board started its agent to deliver it.",
            "カードが実行されていない間に依頼が届いたため、ボードがエージェントを起動して渡しました。",
        )
    };
    files.note_board_history(project, task_id, english, japanese, crate::clock::now());
    Ok(Started { work, resumed })
}
