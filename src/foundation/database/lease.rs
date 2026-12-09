//! Write leases: the locks that keep a read, a check, and a save of one thing apart from another
//! process doing the same, kept as rows of `app_write_leases` in `agboard.db`.
//!
//! A database transaction guards only the save itself. An operation that reads the latest state,
//! checks it, and then saves holds a lease from the read through the save, so two operations on
//! the same thing never overwrite each other with what they read before. A lease is one row per
//! key, taken in a short transaction and given back by deleting the row when the guard is
//! dropped. A row whose holder is gone (its process no longer exists, or the id now belongs to
//! another process) is taken over, so a crash never leaves the thing locked.
//!
//! A lease is never held across a network call or while waiting for a user.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use rusqlite::{OptionalExtension, params};

use super::DatabaseError;
use crate::foundation::process;

/// How often a waiting writer looks again.
const POLL: Duration = Duration::from_millis(10);
/// How often a waiting writer checks whether the holder is still alive.
const LIVENESS_EVERY: Duration = Duration::from_millis(250);

/// A held lease. Dropping it gives the lease back.
#[derive(Debug)]
pub struct Lease {
    database: PathBuf,
    key: String,
    owner: String,
}

/// Why a lease was not taken.
#[derive(Debug)]
pub enum LeaseError {
    /// Another live holder kept it for longer than the wait.
    Busy,
    Database(DatabaseError),
}

impl From<DatabaseError> for LeaseError {
    fn from(error: DatabaseError) -> Self {
        Self::Database(error)
    }
}

impl From<LeaseError> for crate::error::CliError {
    fn from(error: LeaseError) -> Self {
        match error {
            LeaseError::Busy => Self::DatabaseBusy,
            LeaseError::Database(error) => error.into_cli(),
        }
    }
}

impl From<rusqlite::Error> for LeaseError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error.into())
    }
}

/// Take the lease on `key` in the database at `database`, waiting at most `wait` for a live
/// holder.
pub fn acquire(database: &Path, key: &str, wait: Duration) -> Result<Lease, LeaseError> {
    let owner = new_owner();
    // Known as held before the row exists, so no other thread of this process takes it over.
    held().insert(owner.clone());
    let taken = take(database, key, &owner, wait);
    if taken.is_err() {
        held().remove(&owner);
    }
    taken
}

fn take(database: &Path, key: &str, owner: &str, wait: Duration) -> Result<Lease, LeaseError> {
    let began = Instant::now();
    let mut checked = None::<Instant>;
    loop {
        let check_holder = checked.is_none_or(|at| at.elapsed() >= LIVENESS_EVERY);
        if check_holder {
            checked = Some(Instant::now());
        }
        if try_take(database, key, owner, check_holder)? {
            return Ok(Lease {
                database: database.to_path_buf(),
                key: key.to_string(),
                owner: owner.to_string(),
            });
        }
        if began.elapsed() >= wait {
            return Err(LeaseError::Busy);
        }
        std::thread::sleep(POLL);
    }
}

/// One attempt: take the row when it is free, or when `check_holder` and its holder is gone.
fn try_take(
    database: &Path,
    key: &str,
    owner: &str,
    check_holder: bool,
) -> Result<bool, LeaseError> {
    let mut connection = super::ready(database)?;
    super::write_on(&mut connection, |tx| {
        let holder: Option<(String, i64, String)> = tx
            .query_row(
                "SELECT owner, pid, fingerprint FROM app_write_leases WHERE key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(LeaseError::from)?;
        match holder {
            None => {}
            Some((holder, pid, fingerprint))
                if check_holder && is_gone(&holder, pid, &fingerprint) =>
            {
                tx.execute("DELETE FROM app_write_leases WHERE key = ?1", [key])
                    .map_err(LeaseError::from)?;
            }
            Some(_) => return Ok(false),
        }
        let (pid, fingerprint) = me();
        tx.execute(
            "INSERT INTO app_write_leases (key, owner, pid, fingerprint, acquired_at)
             VALUES (?1, ?2, ?3, ?4, unixepoch())",
            params![key, owner, pid, fingerprint],
        )
        .map_err(LeaseError::from)?;
        Ok(true)
    })
}

impl Drop for Lease {
    fn drop(&mut self) {
        held().remove(&self.owner);
        let released = super::connect(&self.database).and_then(|connection| {
            connection
                .execute(
                    "DELETE FROM app_write_leases WHERE key = ?1 AND owner = ?2",
                    params![self.key, self.owner],
                )
                .map_err(DatabaseError::from)
        });
        if let Err(error) = released {
            // The row stays until the next writer finds that no lease of this process holds it.
            eprintln!(
                "agboard: the write lease {} was not given back: {error}",
                self.key
            );
        }
    }
}

/// Whether the holder `owner`, recorded as `pid` with `fingerprint`, no longer holds the lease.
/// A row of this process is gone when no lease of this process holds it (its release failed). A
/// holder in another process whose process cannot be inspected counts as alive while a process
/// with its id exists.
fn is_gone(owner: &str, pid: i64, fingerprint: &str) -> bool {
    let Ok(pid) = u32::try_from(pid) else {
        return true;
    };
    if pid == std::process::id() && fingerprint == me().1 {
        return !held().contains(owner);
    }
    if pid == std::process::id() {
        return true;
    }
    if !process::exists(pid) {
        return true;
    }
    if fingerprint.ends_with(":unknown") {
        return false;
    }
    match process::inspect(pid) {
        Some(found) => found.zombie || found.fingerprint != fingerprint,
        None => false,
    }
}

/// The owners of the leases this process holds now.
fn held() -> std::sync::MutexGuard<'static, HashSet<String>> {
    static HELD: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    HELD.get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// This process's id and fingerprint, read once.
fn me() -> (i64, &'static str) {
    static FINGERPRINT: OnceLock<String> = OnceLock::new();
    let pid = std::process::id();
    let fingerprint = FINGERPRINT.get_or_init(|| process::fingerprint_of(pid));
    (i64::from(pid), fingerprint)
}

/// An owner token no other lease of any process shares.
fn new_owner() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{}-{nanos}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests;
