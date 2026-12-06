//! Resuming the saved session of a board card: finding it, and seeding a new run with it.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::system::{
    runs::RunOwner, store::ContractId, store::RuntimeError, store::RuntimeStore, store::WorkId,
};

/// The provider session a card's earlier run left behind, which can be resumed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSession {
    /// The work item of the run that created the session.
    pub work_id: i64,
    /// `codex` or `claude_code`.
    pub provider: String,
    /// The id the provider reported; the next attempt resumes it.
    pub native_id: String,
    /// The agent that ran the session; `None` for a run that did not record one.
    pub agent_id: Option<String>,
}

impl RuntimeStore {
    /// The latest execution session of a board card that has a provider id, whether or not
    /// its run is still going. `None` when the card never ran from the board, or its runs
    /// never printed an id.
    pub fn board_saved_session(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<Option<SavedSession>, RuntimeError> {
        self.board_saved_session_of(project_id, &RunOwner::Card(task_id))
    }

    /// [`board_saved_session`](Self::board_saved_session) for any owner of runs: a request's
    /// planning run leaves a `planning` session, a card's runs an `execution` one.
    pub fn board_saved_session_of(
        &self,
        project_id: &str,
        owner: &RunOwner,
    ) -> Result<Option<SavedSession>, RuntimeError> {
        let (task_id, request_id) = owner.columns();
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT s.work_id, s.provider, s.native_id,
                        COALESCE((SELECT d.agent_id FROM attempts a
                                  JOIN scheduler_dispatches d ON d.attempt_id = a.id
                                  WHERE a.session_id = s.id ORDER BY a.epoch DESC LIMIT 1),
                                 sw.agent_id)
                     FROM board_runs b JOIN sessions s ON s.work_id = b.work_id
                     LEFT JOIN scheduler_work sw ON sw.work_id = s.work_id
                     WHERE b.project_id = ?1
                       AND ((?2 IS NOT NULL AND b.task_id = ?2)
                            OR (?3 IS NOT NULL AND b.request_id = ?3))
                       AND s.phase = ?4 AND s.native_id IS NOT NULL
                     ORDER BY s.id DESC LIMIT 1",
                    params![project_id, task_id, request_id, owner.phase()],
                    |row| {
                        Ok(SavedSession {
                            work_id: row.get(0)?,
                            provider: row.get(1)?,
                            native_id: row.get(2)?,
                            agent_id: row.get(3)?,
                        })
                    },
                )
                .optional()?)
        })
    }

    /// Records that the attempt of `session` resumed a saved session and failed before the
    /// provider reported it: the session could not be resumed. Its id is forgotten, so a
    /// retry of the same work item starts a new session, and the card's next run does too.
    pub fn record_resume_failure(
        &self,
        work: WorkId,
        session: crate::system::store::SessionId,
        at: i64,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE sessions SET native_id = NULL WHERE id = ?1",
                [session.0],
            )?;
            tx.execute(
                "UPDATE board_runs SET resume_failed_at = COALESCE(resume_failed_at, ?1)
                 WHERE work_id = ?2",
                params![at, work.0],
            )?;
            Ok(())
        })
    }

    /// The latest work item of a board card whose resume of a saved session failed, if any.
    /// A saved session older than it is the one that could not be resumed.
    pub fn board_resume_failure(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<Option<i64>, RuntimeError> {
        self.read(|conn| {
            Ok(conn.query_row(
                "SELECT MAX(work_id) FROM board_runs
                 WHERE project_id = ?1 AND task_id = ?2 AND resume_failed_at IS NOT NULL",
                params![project_id, task_id],
                |row| row.get(0),
            )?)
        })
    }

    /// The agent that ran the latest run of any owner of runs.
    pub fn latest_run_agent_of(
        &self,
        project_id: &str,
        owner: &RunOwner,
    ) -> Result<Option<String>, RuntimeError> {
        let (task_id, request_id) = owner.columns();
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT COALESCE((SELECT d.agent_id FROM scheduler_dispatches d
                                      WHERE d.work_id = b.work_id
                                      ORDER BY d.attempt_id DESC LIMIT 1),
                                     sw.agent_id)
                     FROM board_runs b
                     LEFT JOIN scheduler_work sw ON sw.work_id = b.work_id
                     WHERE b.project_id = ?1
                       AND ((?2 IS NOT NULL AND b.task_id = ?2)
                            OR (?3 IS NOT NULL AND b.request_id = ?3))
                     ORDER BY b.work_id DESC LIMIT 1",
                    params![project_id, task_id, request_id],
                    |row| row.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten())
        })
    }

    /// Keeps what the run of `work` starts a new session with if resuming its saved session
    /// fails: the work of the earlier runs, as the caller wrote it.
    pub fn set_resume_fallback(&self, work: WorkId, text: &str) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_runs SET resume_fallback = ?1 WHERE work_id = ?2",
                params![text, work.0],
            )?;
            Ok(())
        })
    }

    /// What the new session of `work` starts with because resuming its saved session failed:
    /// `None` while the resume has not failed, or when nothing was kept.
    pub fn resume_fallback(&self, work: WorkId) -> Result<Option<String>, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT resume_fallback FROM board_runs
                     WHERE work_id = ?1 AND resume_failed_at IS NOT NULL
                       AND resume_fallback <> ''",
                    [work.0],
                    |row| row.get(0),
                )
                .optional()?)
        })
    }

    /// What was kept for the run of `work` whether or not its resume failed, for a resume the
    /// adapter silently turns into a new session.
    pub fn saved_resume_fallback(&self, work: WorkId) -> Result<Option<String>, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT resume_fallback FROM board_runs
                     WHERE work_id = ?1 AND resume_fallback <> ''",
                    [work.0],
                    |row| row.get(0),
                )
                .optional()?)
        })
    }

    /// Whether a board card has run from the board before, so that a run without a saved
    /// session is a run whose earlier session was never saved.
    pub fn board_card_has_run(&self, project_id: &str, task_id: i64) -> Result<bool, RuntimeError> {
        self.read(|conn| {
            Ok(conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM board_runs WHERE project_id = ?1 AND task_id = ?2)",
                params![project_id, task_id],
                |row| row.get(0),
            )?)
        })
    }

    /// Gives the planning run of a request a planning session to resume, as if an earlier
    /// attempt of that session had stopped for a retry: the scheduler reuses the session, and the
    /// next attempt is a resume of `native_id`. The work item must be a planning run (it has no
    /// contract).
    pub fn seed_planning_session(
        &self,
        work: WorkId,
        provider: &str,
        native_id: &str,
    ) -> Result<(), RuntimeError> {
        if crate::system::scheduler::Provider::parse(provider).is_err()
            || native_id.trim().is_empty()
        {
            return Err(RuntimeError::InvalidInput(
                "a resumable session needs an id",
            ));
        }
        self.write(|tx| {
            tx.execute(
                "INSERT INTO sessions (work_id, phase, provider, native_id)
                 VALUES (?1, 'planning', ?2, ?3)",
                params![work.0, provider, native_id],
            )?;
            let session = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO attempts (session_id, epoch, state, owner_token)
                 VALUES (?1, 1, 'retry_wait', lower(hex(randomblob(32))))",
                params![session],
            )?;
            Ok(())
        })
    }

    /// Gives a work item that was just authorized (its `contract`) the session to resume, as
    /// if an earlier attempt of that session had stopped for a retry. The scheduler then
    /// reuses the session, and the next attempt is a resume of `native_id`.
    pub fn seed_resume_session(
        &self,
        work: WorkId,
        contract: ContractId,
        provider: &str,
        native_id: &str,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| Self::seed_resume_session_in(tx, work, contract, provider, native_id))
    }

    /// [`RuntimeStore::seed_resume_session`] inside a transaction the caller holds.
    pub(crate) fn seed_resume_session_in(
        tx: &rusqlite::Transaction<'_>,
        work: WorkId,
        contract: ContractId,
        provider: &str,
        native_id: &str,
    ) -> Result<(), RuntimeError> {
        if crate::system::scheduler::Provider::parse(provider).is_err()
            || native_id.trim().is_empty()
        {
            return Err(RuntimeError::InvalidInput(
                "a resumable session needs an id",
            ));
        }
        tx.execute(
            "INSERT INTO sessions (work_id, phase, provider, native_id)
             VALUES (?1, 'execution', ?2, ?3)",
            params![work.0, provider, native_id],
        )?;
        let session = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO attempts (session_id, epoch, state, owner_token, contract_id)
             VALUES (?1, 1, 'retry_wait', lower(hex(randomblob(32))), ?2)",
            params![session, contract.0],
        )?;
        Ok(())
    }
}
