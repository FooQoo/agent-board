//! The rows of `app_hook_sessions`: what the hook delivered earlier in each agent session, one
//! JSON text per session key, with the time the session was last seen so that the rows of
//! sessions that never reported their end can be pruned.

use std::path::Path;

use rusqlite::OptionalExtension;

use super::{DatabaseError, ready, write_on};

/// The text kept for session `key`, or `None` when there is none.
pub fn read(db: &Path, key: &str) -> Result<Option<String>, DatabaseError> {
    Ok(ready(db)?
        .query_row(
            "SELECT doc FROM app_hook_sessions WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?)
}

/// Keep `doc` for session `key`, seen at `seen_at` (Unix seconds).
pub fn write(db: &Path, key: &str, doc: &str, seen_at: i64) -> Result<(), DatabaseError> {
    write_on(&mut ready(db)?, |tx| {
        tx.execute(
            "INSERT INTO app_hook_sessions (key, doc, seen_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO UPDATE SET doc = excluded.doc, seen_at = excluded.seen_at",
            rusqlite::params![key, doc, seen_at],
        )?;
        Ok::<_, DatabaseError>(())
    })
}

/// Remove the rows of sessions last seen before `before` (Unix seconds).
pub fn prune(db: &Path, before: i64) -> Result<(), DatabaseError> {
    write_on(&mut ready(db)?, |tx| {
        tx.execute("DELETE FROM app_hook_sessions WHERE seen_at < ?1", [before])?;
        Ok::<_, DatabaseError>(())
    })
}
