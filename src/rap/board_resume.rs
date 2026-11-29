//! Resuming the saved session of a board card: finding it, and seeding a new run with it.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::{ContractId, RapError, RapStore, WorkId};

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
}

impl RapStore {
    /// The latest execution session of a board card that has a provider id, whether or not
    /// its run is still going. `None` when the card never ran from the board, or its runs
    /// never printed an id.
    pub fn board_saved_session(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<Option<SavedSession>, RapError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT s.work_id, s.provider, s.native_id
                     FROM board_runs b JOIN sessions s ON s.work_id = b.work_id
                     WHERE b.project_id = ?1 AND b.task_id = ?2
                       AND s.phase = 'execution' AND s.native_id IS NOT NULL
                     ORDER BY s.id DESC LIMIT 1",
                    params![project_id, task_id],
                    |row| {
                        Ok(SavedSession {
                            work_id: row.get(0)?,
                            provider: row.get(1)?,
                            native_id: row.get(2)?,
                        })
                    },
                )
                .optional()?)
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
    ) -> Result<(), RapError> {
        if !matches!(provider, "codex" | "claude_code") || native_id.trim().is_empty() {
            return Err(RapError::InvalidInput("a resumable session needs an id"));
        }
        self.write(|tx| {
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
        })
    }
}
