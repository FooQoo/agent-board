//! Following board writes in `agboard.db`.
//!
//! A board write bumps its project's row in `board_revisions` in the same transaction. One
//! connection of the server checks SQLite's `data_version`, which changes whenever another
//! connection commits, every [`DB_INTERVAL`]; when it changed, the follower reads the revisions
//! and queues a reload of every project whose revision moved (and announces the summaries of a
//! project whose summary revision moved). So a write from another process
//! (the CLI, a hook) is picked up even when its `POST /api/notify` never arrives. The check reads
//! only the shared memory of the WAL until something was committed, so it costs next to nothing
//! while the board is quiet.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use tokio::sync::mpsc;

use super::Target;
use crate::domain::ProjectId;

/// How often the follower asks the database whether anything was committed.
pub const DB_INTERVAL: Duration = Duration::from_millis(200);

/// Stops the follower's thread when dropped.
pub(super) struct DbWatch {
    stop: Arc<AtomicBool>,
}

impl Drop for DbWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Follow `database` on a thread of its own and queue a reload for every project whose revision
/// moves. A database that does not exist yet is waited for, never created.
pub(super) fn spawn(database: PathBuf, tx: mpsc::UnboundedSender<Target>) -> DbWatch {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let _ = std::thread::Builder::new()
        .name("board-db-watch".into())
        .spawn(move || {
            let mut follower = Follower::default();
            while !flag.load(Ordering::Relaxed) {
                for target in follower.poll(&database) {
                    if tx.send(target).is_err() {
                        return;
                    }
                }
                std::thread::sleep(DB_INTERVAL);
            }
        });
    DbWatch { stop }
}

/// The revisions seen at the last check. The first check is the baseline and reports nothing.
#[derive(Default)]
pub struct Follower {
    connection: Option<Connection>,
    data_version: Option<i64>,
    revisions: Option<HashMap<String, i64>>,
}

impl Follower {
    /// What changed since the last check: a project whose board revision moved is reloaded, and
    /// one whose summary revision (`<project>/notify`) moved announces its summaries. A database
    /// that cannot be read reports nothing, and the next check opens it again.
    pub fn poll(&mut self, database: &Path) -> Vec<Target> {
        match self.check(database) {
            Ok(changed) => changed,
            Err(_) => {
                self.connection = None;
                self.data_version = None;
                Vec::new()
            }
        }
    }

    fn check(&mut self, database: &Path) -> rusqlite::Result<Vec<Target>> {
        if self.connection.is_none() {
            if !database.is_file() {
                return Ok(Vec::new());
            }
            // Read-write without CREATE, and `query_only`: a read-only connection cannot create
            // the `-shm` file of the WAL.
            let connection = Connection::open_with_flags(
                database,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            connection.busy_timeout(Duration::from_secs(1))?;
            connection.pragma_update(None, "query_only", true)?;
            self.connection = Some(connection);
        }
        let Some(connection) = self.connection.as_ref() else {
            return Ok(Vec::new());
        };
        let version: i64 = connection.pragma_query_value(None, "data_version", |row| row.get(0))?;
        if self.data_version == Some(version) {
            return Ok(Vec::new());
        }
        let now = read_revisions(connection)?;
        self.data_version = Some(version);
        let changed = match &self.revisions {
            None => Vec::new(),
            Some(before) => now
                .iter()
                .filter(|(id, revision)| before.get(*id) != Some(revision))
                .filter_map(|(key, _)| target_of(key))
                .collect(),
        };
        self.revisions = Some(now);
        Ok(changed)
    }
}

/// The target a revision key stands for: `<project>` for the board, `<project>/notify` for
/// the summaries.
fn target_of(key: &str) -> Option<Target> {
    match key.strip_suffix("/notify") {
        Some(id) => ProjectId::from_str(id).ok().map(Target::Notify),
        None => ProjectId::from_str(key).ok().map(Target::Project),
    }
}

fn read_revisions(connection: &Connection) -> rusqlite::Result<HashMap<String, i64>> {
    let mut statement = connection.prepare("SELECT project_id, revision FROM board_revisions")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

#[cfg(test)]
#[path = "db_tests.rs"]
mod tests;
