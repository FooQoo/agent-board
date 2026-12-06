//! Changing a task's run state, by a person or through a session's connection.

use chrono::{DateTime, Utc};

use super::super::FileStore;
use super::super::model::TaskView;
use super::super::reader;
use super::assignment::ConnectionRole;
use super::{
    HistoryKind, Transition, lock_project, save_task, stamp, task_waits, transition_event,
};
use crate::domain::{Actor, ChangeContext, Changed, ProjectId, RunState, check_run_report};
use crate::error::CliError;

/// Who reports a run state: the person on the board, a session through its connection (its
/// secret), or a command line without a connection.
#[derive(Debug, Clone, Copy)]
pub enum Reporter<'a> {
    Person,
    Connection(&'a str),
    Unconnected,
}

/// What a run-state report did. `managed_by_board_run` says the board runs the card now: the
/// state follows the run, nothing was changed, and the report is not an error.
#[derive(Debug, Clone)]
pub struct RunReport {
    pub value: TaskView,
    pub changed: bool,
    pub managed_by_board_run: bool,
}

impl FileStore {
    /// A run-state report from the board or the command line: the one function both entrances
    /// call. Under the project lock it first asks whether the board runs the card (the card's or
    /// its epic's newest run is open); such a card is left as it is and the report succeeds with
    /// `managed_by_board_run`. A database that cannot be read is an error, so a report is never
    /// let through on a guess. Otherwise the report follows [`FileStore::set_agent_status`]'s
    /// rules: a connection is checked, a person cannot report through a connection, and a command
    /// line without one is refused.
    pub fn report_run_state(
        &self,
        project: &ProjectId,
        id: i64,
        state: RunState,
        ctx: ChangeContext,
        reporter: Reporter<'_>,
        now: DateTime<Utc>,
    ) -> Result<RunReport, CliError> {
        self.set_agent_status_guarded(project, id, state, ctx, now, reporter, BoardRun::Ask)
    }

    /// Change a task's run state. Only an AI-owned task in Doing can run or pause, and only
    /// idle to running, running to paused, and paused to running are allowed. An agent may
    /// pause its own running task (the stale-running reminder asks for it) but cannot
    /// run a task that waits for answers. A state that is already set is not a change,
    /// whatever the reason. Waiting is never stored: it is read from the questions.
    pub fn set_agent_status(
        &self,
        project: &ProjectId,
        id: i64,
        state: RunState,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.set_agent_status_guarded(
            project,
            id,
            state,
            ctx,
            now,
            Reporter::Person,
            BoardRun::Skip,
        )
        .map(RunReport::into_changed)
    }

    /// [`FileStore::set_agent_status`] for a command line without a connection. AI state changes
    /// require a verified connection even when the first agent is the only registered agent.
    pub fn set_agent_status_unconnected(
        &self,
        project: &ProjectId,
        id: i64,
        state: RunState,
        ctx: ChangeContext,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.set_agent_status_guarded(
            project,
            id,
            state,
            ctx,
            now,
            Reporter::Unconnected,
            BoardRun::Skip,
        )
        .map(RunReport::into_changed)
    }

    /// [`FileStore::set_agent_status`] for a session that acts through its connection. The secret
    /// is checked under the project lock before anything else, so a session without one, with a
    /// replaced one, or from another agent leaves no trace. A free card is taken by the first
    /// connection that sets it running; a card of another agent is refused.
    pub fn set_agent_status_connected(
        &self,
        project: &ProjectId,
        id: i64,
        state: RunState,
        ctx: ChangeContext,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        self.set_agent_status_guarded(
            project,
            id,
            state,
            ctx,
            now,
            Reporter::Connection(secret),
            BoardRun::Skip,
        )
        .map(RunReport::into_changed)
    }

    #[allow(clippy::too_many_arguments)]
    fn set_agent_status_guarded(
        &self,
        project: &ProjectId,
        id: i64,
        state: RunState,
        ctx: ChangeContext,
        now: DateTime<Utc>,
        reporter: Reporter<'_>,
        board_run: BoardRun,
    ) -> Result<RunReport, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        // While the board runs the card its state is derived from the run: checked under the lock,
        // so a run that starts or ends cannot slip between the check and the save.
        if board_run == BoardRun::Ask
            && crate::runtime::run_state::is_board_managed(shared, project, id)?
        {
            let mut value = reader::read_task_locked(shared, project, id)?;
            crate::runtime::run_state::view::put_on_task(shared, project, &mut value);
            return Ok(RunReport {
                value,
                changed: false,
                managed_by_board_run: true,
            });
        }
        let secret = match reporter {
            Reporter::Person => None,
            Reporter::Connection(_) | Reporter::Unconnected if ctx.actor == Actor::Human => {
                return Err(CliError::HumanOnly {
                    action: "Changing a run state from the command line as a person".into(),
                });
            }
            Reporter::Connection(secret) => Some(secret),
            Reporter::Unconnected => return Err(CliError::NotConnected),
        };
        let validate = |verified: Option<&super::assignment::Verified>| {
            if let Some(verified) = verified {
                if task.assignee != crate::domain::Assignee::Ai {
                    return Err(CliError::NotAssignee { id });
                }
                let owner = super::assignment::resolve_agent_id_locked(
                    shared,
                    &project_dir,
                    task.agent_id.as_deref(),
                )?;
                // An orchestrator may set the state of any agent's card.
                if verified.role == ConnectionRole::Agent && owner != verified.agent_id {
                    return Err(CliError::NotAssignee { id });
                }
            }
            check_run_report(&task.snapshot(), state, ctx.actor)?;
            if ctx.actor == Actor::Ai
                && state == RunState::Running
                && task_waits(shared, project, id)?
            {
                return Err(CliError::QuestionsUnanswered { id });
            }
            Ok(())
        };
        let at = stamp(now);
        let verified = if let Some(secret) = secret {
            Some(super::assignment::authorize_locked(
                shared,
                &project_dir,
                secret,
                at,
                |verified| validate(Some(verified)),
            )?)
        } else {
            validate(None)?;
            None
        };
        let run_connection = match (&verified, state) {
            (Some(verified), RunState::Running) if verified.role == ConnectionRole::Agent => {
                Some(verified.connection_id.clone())
            }
            _ => None,
        };
        // An orchestrator never claims a card: it keeps its agent.
        let claimed_by = verified.as_ref().and_then(|v| v.agent_id.clone());
        let claims = claimed_by
            .as_deref()
            .is_some_and(|agent| task.agent_id.as_deref() != Some(agent));
        // A request without a verified connection (the web UI) never changes the connection, so
        // the same state is a no-op whatever connection the card is on.
        if task.agent_status == state
            && !claims
            && (claimed_by.is_none() || task.run_connection_id == run_connection)
        {
            return Ok(RunReport {
                value: reader::read_task_locked(shared, project, id)?,
                changed: false,
                managed_by_board_run: false,
            });
        }
        if task.agent_status == state {
            // The same state on another connection (a switch) or a free card: only the owner
            // and the connection change, so there is no history line of a transition.
            if claimed_by.is_some() {
                if claims {
                    task.agent_id = claimed_by.clone();
                    task.assignment_generation += 1;
                }
                task.run_connection_id = run_connection;
                task.updated_at = at;
                save_task(shared, &project_dir, &task)?;
            }
            return Ok(RunReport {
                value: reader::read_task_locked(shared, project, id)?,
                changed: true,
                managed_by_board_run: false,
            });
        }
        if claims {
            task.agent_id = claimed_by.clone();
            task.assignment_generation += 1;
        }
        task.run_connection_id = run_connection;
        let event = transition_event(Transition {
            language: self.history_language(project, &task)?,
            kind: HistoryKind::Agent,
            reason: Some(&ctx.reason),
            from_task: Some(task.task_status),
            to_task: task.task_status,
            from_agent: Some(task.agent_status),
            to_agent: state,
            at,
        })?;
        task.agent_status = state;
        task.agent_status_changed_at = at;
        task.updated_at = at;
        task.history.push(event);
        save_task(shared, &project_dir, &task)?;
        Ok(RunReport {
            value: reader::read_task_locked(shared, project, id)?,
            changed: true,
            managed_by_board_run: false,
        })
    }
}

/// Whether a report asks the board's database first. Only [`FileStore::report_run_state`], the
/// entrances' function, does; the plain setters are for callers that already know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoardRun {
    Ask,
    Skip,
}

impl RunReport {
    fn into_changed(self) -> Changed<TaskView> {
        Changed {
            value: self.value,
            changed: self.changed,
        }
    }
}
