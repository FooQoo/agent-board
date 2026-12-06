//! Telling a session the board started from a session the user opened by hand.

use std::path::Path;

use rusqlite::params;

use crate::error::CliError;
use crate::system::{store::RuntimeError, store::RuntimeStore};

/// Whether one of `processes` runs work the board has not released, read from the board's
/// database beside `shared` (see [`RuntimeStore::runs_any_work_of`]). No database means no work.
pub fn runs_board_work(shared: &Path, processes: &[(u32, String)]) -> Result<bool, CliError> {
    let database = crate::system::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    if !database.is_file() {
        return Ok(false);
    }
    RuntimeStore::open(&database)
        .and_then(|store| store.runs_any_work_of(processes))
        .map_err(|error| CliError::DatabaseError {
            reason: error.to_string(),
        })
}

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
