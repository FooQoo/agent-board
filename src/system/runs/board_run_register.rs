//! Registering the run of a card in one transaction.

use crate::system::{store::NewWork, store::RuntimeError, store::RuntimeStore, store::WorkId};

/// What [`RuntimeStore::register_card_run`] records.
pub struct CardRunRecord<'a> {
    pub work: NewWork<'a>,
    /// The card's number, or the run key of an epic's run.
    pub task_id: i64,
    pub provider: crate::system::scheduler::Provider,
    /// The agent the run keeps; `None` for a card's run that starts as the card's agent.
    pub kept_agent: Option<&'a str>,
    /// The first message, authorized for direct execution.
    pub brief: &'a [u8],
    pub authorized_by: &'a str,
    pub now: i64,
    /// The provider and the id of the saved session the run resumes.
    pub resume: Option<(&'a str, &'a str)>,
    /// A person explicitly had this card of a planned epic started alone (`--force`). A run of
    /// the card that continues a forced run is marked as well, without this.
    pub forced: bool,
    /// The run of the card that waits to start and gives way to this one. The caller has
    /// given back what it holds outside the database (`RuntimeHost::prepare_replace`).
    pub replaces: Option<WorkId>,
}

/// Why [`RuntimeStore::register_card_run`] is refused when the run it replaces has started
/// meanwhile: that run keeps the card.
pub const REPLACED_RUN_STARTED: &str = "replacing a run that has started";

impl RuntimeStore {
    /// Registers the run of a card (or of an epic, by its run key) in one transaction: the run it
    /// replaces is closed first, then the work item, its provider and kept agent, the authorized
    /// first message, the saved session it resumes, and the link to the card are written. A
    /// failure leaves none of them behind, so no work item is ever left without the card it runs,
    /// and a run that was to give way still waits when the new one cannot be registered.
    pub fn register_card_run(&self, run: &CardRunRecord<'_>) -> Result<WorkId, RuntimeError> {
        self.write(|tx| {
            if let Some(old) = run.replaces
                && !Self::finish_run_in(tx, old, run.now, crate::system::cleanup::RunEnd::Replaced)?
            {
                return Err(RuntimeError::Conflict(REPLACED_RUN_STARTED));
            }
            let item = Self::create_work_in(tx, &run.work)?;
            crate::system::scheduler::configure_agent_work_in(
                tx,
                item.id,
                run.provider,
                false,
                run.kept_agent,
            )?;
            let contract = self.authorize_direct_execution_in(
                tx,
                item.id,
                run.brief,
                run.authorized_by,
                run.now,
            )?;
            if let Some((provider, native_id)) = run.resume {
                Self::seed_resume_session_in(tx, item.id, contract.id, provider, native_id)?;
            }
            // A run that continues a forced run keeps its exception: read before the new row,
            // which would otherwise be the card's latest run.
            // The start that registers the run has checked that it continues the forced run.
            let continues = Self::card_run_forced_in(tx, run.work.project_id, run.task_id, None)?;
            Self::link_board_run_in(tx, item.id, run.work.project_id, run.task_id)?;
            if run.forced || continues {
                tx.execute(
                    "UPDATE board_runs SET forced = 1 WHERE work_id = ?1",
                    [item.id.0],
                )?;
            }
            Ok(item.id)
        })
    }

    /// Let the run of `work` start as its card's agent again, instead of the agent it keeps: the
    /// card has just taken that agent. An attempt reserved before keeps the agent it was
    /// reserved as, which is the same one.
    pub fn drop_kept_agent(&self, work: WorkId) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE scheduler_work SET agent_id = NULL WHERE work_id = ?1",
                [work.0],
            )?;
            Ok(())
        })
    }

    /// Whether the latest run of the card was started alone by a person's explicit instruction,
    /// or continues such a run (`board_runs.forced`): its next run continues it. A card with no
    /// run of its own, or whose latest run was not forced, answers `false`. With `epic`, a run of
    /// that epic registered after the card's latest run took the card over: the forced run ended
    /// there, and the answer is `false`.
    pub fn card_run_forced(
        &self,
        project_id: &str,
        task_id: i64,
        epic: Option<&str>,
    ) -> Result<bool, RuntimeError> {
        self.read(|conn| Self::card_run_forced_in(conn, project_id, task_id, epic))
    }

    fn card_run_forced_in(
        conn: &rusqlite::Connection,
        project_id: &str,
        task_id: i64,
        epic: Option<&str>,
    ) -> Result<bool, RuntimeError> {
        use rusqlite::OptionalExtension;
        // A run of the epic after the card's latest run is after every earlier run of the card
        // too, so then no row is left.
        let forced: Option<i64> = conn
            .query_row(
                "SELECT b.forced FROM board_runs b
                 WHERE b.project_id = ?1 AND b.task_id = ?2
                   AND NOT EXISTS (
                       SELECT 1 FROM epic_runs r
                       JOIN board_runs e ON e.project_id = r.project_id AND e.task_id = r.run_key
                       WHERE r.project_id = ?1 AND r.epic_id = ?3 AND e.work_id > b.work_id)
                 ORDER BY b.work_id DESC LIMIT 1",
                rusqlite::params![project_id, task_id, epic],
                |row| row.get(0),
            )
            .optional()?;
        Ok(forced == Some(1))
    }
}
