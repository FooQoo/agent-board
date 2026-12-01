//! Telling a session the board started from a session the user opened by hand.

use rusqlite::params;

use super::{RuntimeError, RuntimeStore};

impl RuntimeStore {
    /// Whether one of `processes` (a process id and its fingerprint) is the provider process of
    /// a work item the board has not released. A session the board started has such a process
    /// among its ancestors; a chat the user opened by hand never does. Every process of the
    /// chain is checked, not only the chat itself. Work recorded with the fingerprint
    /// `<pid>:unknown` (the board could not inspect the process when it started it) is matched
    /// by its process id alone, since the process is known to be alive.
    pub fn runs_any_work_of(&self, processes: &[(u32, String)]) -> Result<bool, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT 1 FROM scheduler_dispatches
                 WHERE state != 'released' AND pid = ?1
                   AND (process_fingerprint = ?2 OR process_fingerprint = ?3)
                 LIMIT 1",
            )?;
            for (pid, fingerprint) in processes {
                let unknown = format!("{pid}:unknown");
                if statement.exists(params![pid, fingerprint, unknown])? {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }
}
