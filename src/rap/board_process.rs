//! Telling a session the board started from a session the user opened by hand.

use rusqlite::params;

use super::{RapError, RapStore};

impl RapStore {
    /// Whether one of `processes` (a process id and its fingerprint) is the provider process of
    /// a work item the board has not released. A session the board started has such a process
    /// among its ancestors; a chat the user opened by hand never does.
    pub fn runs_any_work_of(&self, processes: &[(u32, String)]) -> Result<bool, RapError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT 1 FROM scheduler_dispatches
                 WHERE state != 'released' AND pid = ?1 AND process_fingerprint = ?2
                 LIMIT 1",
            )?;
            for (pid, fingerprint) in processes {
                if statement.exists(params![pid, fingerprint])? {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }
}
