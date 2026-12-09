//! The app-level settings rows of `app_documents`: one JSON text per id. A store reads its row
//! with [`read`] and changes it with [`update`], which does the read, the decision, and the write
//! in one `BEGIN IMMEDIATE` transaction, so two writers never interleave.

use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;

use super::{DatabaseError, ready, write_on};

/// The database file of a data area.
pub fn database_in(data_dir: &Path) -> PathBuf {
    data_dir.join(crate::brand::DB_FILE)
}

fn select(connection: &rusqlite::Connection, id: &str) -> Result<Option<String>, DatabaseError> {
    Ok(connection
        .query_row("SELECT doc FROM app_documents WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?)
}

/// The text of row `id`, or `None` when there is no row. A new database file gets its schema.
pub fn read(db: &Path, id: &str) -> Result<Option<String>, DatabaseError> {
    select(&ready(db)?, id)
}

/// Read row `id`, let `change` decide, and write what it returns, in one transaction. `change`
/// gets the saved text and returns the new text (`None` leaves the row as it is) and a value for
/// the caller. When `change` fails, nothing is written.
pub fn update<T, E: From<DatabaseError>>(
    db: &Path,
    id: &str,
    change: impl FnOnce(Option<String>) -> Result<(Option<String>, T), E>,
) -> Result<T, E> {
    if let Some(parent) = db.parent() {
        std::fs::create_dir_all(parent).map_err(DatabaseError::from)?;
    }
    let mut connection = ready(db)?;
    write_on(&mut connection, |tx| {
        let (text, value) = change(select(tx, id)?)?;
        if let Some(text) = text {
            tx.execute(
                "INSERT INTO app_documents (id, doc) VALUES (?1, ?2)
                 ON CONFLICT (id) DO UPDATE SET doc = excluded.doc",
                [id, text.as_str()],
            )
            .map_err(DatabaseError::from)?;
        }
        Ok(value)
    })
}

/// The text of row `id` of the data area `data_dir`, or `None` when there is no row or the
/// database cannot be read: for the stores that treat an unreadable state as an empty one.
pub fn load(data_dir: &Path, id: &str) -> Option<String> {
    read(&database_in(data_dir), id).ok().flatten()
}

/// Replace row `id` of the data area `data_dir` with `text`.
pub fn store(data_dir: &Path, id: &str, text: &str) -> Result<(), DatabaseError> {
    update::<(), DatabaseError>(&database_in(data_dir), id, |_| {
        Ok((Some(text.to_string()), ()))
    })
}

/// Put `text` in row `id`, whatever it was. For tests, which need a damaged or a prepared row.
pub fn put_for_test(db: &Path, id: &str, text: &str) {
    update::<(), DatabaseError>(db, id, |_| Ok((Some(text.to_string()), ()))).unwrap();
}
