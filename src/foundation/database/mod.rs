//! Opening `agboard.db`: its one schema, the version stamps that guard the file, the connection
//! settings, and the read and write helpers every layer goes through.
//!
//! The file holds both the board state, written by the business layer, and the run records,
//! written by the system layer, so the opening machinery lives here, below both. A write is one
//! `BEGIN IMMEDIATE` transaction; a second writer waits up to [`BUSY_TIMEOUT`] and then gets a
//! busy error, which [`DatabaseError::into_cli`] maps to `database_busy`.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};

use crate::error::CliError;

pub mod documents;
pub mod hook_sessions;
pub mod lease;

/// The one schema of the database. There are no migrations: a change to the schema raises
/// [`SCHEMA_VERSION`], and a database at another version is refused.
const SCHEMA: &str = include_str!("schema.sql");
/// The version stamped in `user_version`.
pub const SCHEMA_VERSION: i64 = 41;
/// Marks the file as an Agent Board database (`application_id`), so another SQLite file at the
/// same path is never written to.
pub const APPLICATION_ID: i64 = 0x0052_4150;
/// How long a connection waits for a lock another writer holds.
pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("the file is not a Agent Board database")]
    Foreign,
    #[error(
        "the Agent Board database is at schema version {0}, but this build uses only version {SCHEMA_VERSION}; move the database aside to start with a new one"
    )]
    UnsupportedSchema(i64),
}

/// Whether SQLite refused because another connection holds the lock for longer than the busy
/// timeout.
pub fn is_busy(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

/// A SQLite failure as a CLI error: `database_busy` when another writer holds the lock, and
/// `database_error` otherwise.
pub fn sqlite_to_cli(error: rusqlite::Error) -> CliError {
    if is_busy(&error) {
        CliError::DatabaseBusy
    } else {
        CliError::DatabaseError {
            reason: error.to_string(),
        }
    }
}

impl DatabaseError {
    /// Whether this is a busy or locked refusal from SQLite.
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Sqlite(error) if is_busy(error))
    }

    /// The CLI error for this failure: `database_busy` for a busy refusal, `database_error`
    /// otherwise.
    pub fn into_cli(self) -> CliError {
        match self {
            Self::Sqlite(error) => sqlite_to_cli(error),
            other => CliError::DatabaseError {
                reason: other.to_string(),
            },
        }
    }
}

impl From<DatabaseError> for CliError {
    fn from(error: DatabaseError) -> Self {
        error.into_cli()
    }
}

/// Open a connection with the settings every user of the database shares: `synchronous=FULL`,
/// `foreign_keys=ON`, and a [`BUSY_TIMEOUT`] wait for a lock. The file is created owner-only
/// when it does not exist; SQLite gives its `-wal` and `-shm` files the same permissions.
pub fn connect(path: &Path) -> Result<Connection, DatabaseError> {
    connect_with_timeout(path, BUSY_TIMEOUT)
}

/// [`connect`] with another busy timeout.
pub fn connect_with_timeout(path: &Path, timeout: Duration) -> Result<Connection, DatabaseError> {
    create_private(path)?;
    let connection = Connection::open(path)?;
    connection.busy_timeout(timeout)?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    Ok(connection)
}

#[cfg(unix)]
fn create_private(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
    {
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        other => other.map(drop),
    }
}

#[cfg(not(unix))]
fn create_private(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Check the stamps of the file the transaction is on, and create the whole schema when the file
/// is new or empty. A foreign file or a database at another schema version is refused, never
/// changed.
pub fn initialize(tx: &Transaction<'_>) -> Result<(), DatabaseError> {
    let application_id: i64 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if application_id == 0 && version == 0 {
        let has_tables: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%')",
            [],
            |row| row.get(0),
        )?;
        if has_tables {
            return Err(DatabaseError::Foreign);
        }
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    } else if application_id != APPLICATION_ID {
        return Err(DatabaseError::Foreign);
    } else if version != SCHEMA_VERSION {
        return Err(DatabaseError::UnsupportedSchema(version));
    }
    Ok(())
}

/// Open the database at `path`: check or create the schema in one write transaction, run `setup`
/// in that same transaction, commit, and switch the file to `journal_mode=WAL` (the mode persists
/// in the file). Returns the connection.
pub fn open_with<E: From<DatabaseError>>(
    path: &Path,
    setup: impl FnOnce(&Transaction<'_>) -> Result<(), E>,
) -> Result<Connection, E> {
    let mut connection = connect(path)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(DatabaseError::from)?;
    initialize(&tx)?;
    setup(&tx)?;
    tx.commit().map_err(DatabaseError::from)?;
    // After the check, so a foreign file is never switched.
    switch_to_wal(&connection)?;
    keep_open(path)?;
    Ok(connection)
}

/// Switch the file to WAL. The switch needs the file to itself, and SQLite refuses it with
/// `SQLITE_BUSY` at once, without its busy wait, while another connection still reads the new
/// file in the old journal mode. That happens when several threads or processes create the same
/// new file at once, so the switch is tried again for up to [`BUSY_TIMEOUT`].
fn switch_to_wal(connection: &Connection) -> Result<(), DatabaseError> {
    let deadline = std::time::Instant::now() + BUSY_TIMEOUT;
    loop {
        let switched = connection
            .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0));
        match switched {
            Ok(mode) if mode.eq_ignore_ascii_case("wal") => return Ok(()),
            Ok(_) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(mode) => {
                return Err(rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                    Some(format!("the journal mode stayed {mode}")),
                )
                .into());
            }
            Err(error) if is_busy(&error) && std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// One idle connection per database, held for the life of the process.
///
/// Every operation opens and closes its own connection. In WAL mode, when the last connection of
/// a process to a file closes, SQLite checkpoints the log, unmaps and closes the shared-memory
/// file, and deletes both side files, and it does part of that while holding its process-wide
/// file lock, which every other open and close in the process waits for. Under load that took
/// seconds in a server with many threads. Keeping one connection open means the last one never
/// closes while the process runs. The connection holds no lock and no transaction.
static KEEPERS: std::sync::Mutex<Vec<(std::path::PathBuf, Connection)>> =
    std::sync::Mutex::new(Vec::new());

fn keep_open(path: &Path) -> Result<(), DatabaseError> {
    let key = path.canonicalize()?;
    let mut keepers = KEEPERS.lock().unwrap_or_else(|e| e.into_inner());
    if keepers.iter().any(|(kept, _)| *kept == key) {
        return Ok(());
    }
    let connection = connect(path)?;
    // The first read maps the shared memory, so it stays mapped from now on.
    connection.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
    keepers.push((key, connection));
    Ok(())
}

/// [`open_with`] with nothing more to do in the transaction.
pub fn open(path: &Path) -> Result<Connection, DatabaseError> {
    open_with(path, |_| Ok(()))
}

/// A connection to the database, checked once per process. A file that already carries this
/// build's stamps is used as it is, without a write lock, so a process that only reads never
/// waits for a writer; a new file, or one with other stamps, goes through [`open`].
pub fn ready(path: &Path) -> Result<Connection, DatabaseError> {
    if is_kept(path) {
        return connect(path);
    }
    if path.is_file() {
        let connection = connect(path)?;
        let application_id: i64 =
            connection.pragma_query_value(None, "application_id", |r| r.get(0))?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if application_id == APPLICATION_ID && version == SCHEMA_VERSION {
            keep_open(path)?;
            return Ok(connection);
        }
    }
    open(path)
}

fn is_kept(path: &Path) -> bool {
    path.canonicalize().is_ok_and(|key| {
        KEEPERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|(kept, _)| *kept == key)
    })
}

/// Run `op` on a fresh connection, for reading.
pub fn read<T, E: From<DatabaseError>>(
    path: &Path,
    op: impl FnOnce(&Connection) -> Result<T, E>,
) -> Result<T, E> {
    op(&connect(path)?)
}

/// Run `op` in one `BEGIN IMMEDIATE` transaction on a fresh connection and commit it when `op`
/// succeeds. This is the commit point of a save: nothing is visible before it, and an `Err` rolls
/// everything back.
pub fn write<T, E: From<DatabaseError>>(
    path: &Path,
    op: impl FnOnce(&Transaction<'_>) -> Result<T, E>,
) -> Result<T, E> {
    let mut connection = connect(path)?;
    write_on(&mut connection, op)
}

/// [`write`] on a connection the caller holds.
pub fn write_on<T, E: From<DatabaseError>>(
    connection: &mut Connection,
    op: impl FnOnce(&Transaction<'_>) -> Result<T, E>,
) -> Result<T, E> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(DatabaseError::from)?;
    let result = op(&tx)?;
    tx.commit().map_err(DatabaseError::from)?;
    Ok(result)
}

#[cfg(test)]
mod tests;
