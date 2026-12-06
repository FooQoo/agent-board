//! Durable work and execution state for Agent Board.

pub mod acp_agent;
pub mod board_context;
mod board_process;
mod board_resume;
mod board_run_implement;
mod board_run_register;
mod board_run_requests;
mod board_run_stop;
mod board_runs;
pub mod card_runs;
mod cli_error;
mod contracts;
mod documents;
mod epic_runs;
pub mod execution;
pub mod folders;
pub mod host;
mod model;
mod recovery;
pub mod resources;
pub mod run_end;
pub mod run_log_source;
mod run_owner;
pub mod run_state;
pub mod runlog;
pub mod scheduler;
pub mod turn_context;
pub mod worktree;

pub use board_process::runs_board_work;
pub use board_resume::SavedSession;
pub use board_run_implement::PendingImplementation;
pub use board_run_register::CardRunRecord;
pub use board_run_requests::{BoardRunLink, EndedPlanRun, RequestPlanRun};
pub use board_runs::{BoardRunState, RunSession};
pub use contracts::*;
pub use documents::DocumentHash;
pub use epic_runs::{EpicRunRow, is_run_key, release_deleted_epic_run};
pub use host::RuntimeHost;
pub use model::*;
pub use recovery::RecoveryRow;
pub use run_owner::RunOwner;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The one schema of the database. There are no migrations: a change to the schema raises
/// [`SCHEMA_VERSION`], and a database at another version is refused.
const SCHEMA: &str = include_str!("schema.sql");
/// The version stamped in `user_version`.
pub(crate) const SCHEMA_VERSION: i64 = 28;
/// Marks the file as an Agent Board database (`application_id`), so another SQLite file at the
/// same path is never written to.
const APPLICATION_ID: i64 = 0x0052_4150;

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("the file is not a Agent Board database")]
    ForeignDatabase,
    #[error(
        "the Agent Board database is at schema version {0}, but this build uses only version {SCHEMA_VERSION}; move the database aside to start with a new one"
    )]
    UnsupportedSchema(i64),
    #[error("{0}")]
    InvalidInput(&'static str),
    #[error("{0} conflicts with current Agent Board state")]
    Conflict(&'static str),
    #[error("Agent Board document {0} is missing, unreadable, or has changed")]
    DocumentIntegrity(String),
    #[error("Agent Board {0} was not found")]
    NotFound(&'static str),
}

/// A handle to one database shared by all Agent Board projects on this host.
#[derive(Clone, Debug)]
pub struct RuntimeStore {
    database: PathBuf,
}

impl RuntimeStore {
    /// Opens an Agent Board database at the supplied file path, creating its schema when the
    /// file is new or empty. A database at another schema version is refused, never changed.
    ///
    /// The caller must supply a trusted, user-private data directory. This path is
    /// local runtime configuration, never a path taken from a remote request.
    pub fn open(database: &Path) -> Result<Self, RuntimeError> {
        let store = Self {
            database: database.to_owned(),
        };
        let mut connection = store.connect()?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let application_id: i64 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if application_id == 0 && version == 0 {
            let has_tables: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%')",
                [],
                |row| row.get(0),
            )?;
            if has_tables {
                return Err(RuntimeError::ForeignDatabase);
            }
            tx.execute_batch(SCHEMA)?;
            tx.pragma_update(None, "application_id", APPLICATION_ID)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        } else if application_id != APPLICATION_ID {
            return Err(RuntimeError::ForeignDatabase);
        } else if version != SCHEMA_VERSION {
            return Err(RuntimeError::UnsupportedSchema(version));
        }
        store.recover_documents(&tx)?;
        tx.commit()?;
        Ok(store)
    }

    /// Registers an epic, a standalone task, or an epic's child task.
    pub fn create_work(&self, input: NewWork<'_>) -> Result<WorkItem, RuntimeError> {
        self.write(|tx| Self::create_work_in(tx, &input))
    }

    /// [`RuntimeStore::create_work`] inside a transaction the caller holds.
    pub(crate) fn create_work_in(
        tx: &Transaction<'_>,
        input: &NewWork<'_>,
    ) -> Result<WorkItem, RuntimeError> {
        let workspace = input.workspace.canonicalize()?;
        let workspace =
            workspace
                .to_str()
                .filter(|_| workspace.is_dir())
                .ok_or(RuntimeError::InvalidInput(
                    "workspace must be a UTF-8 directory",
                ))?;
        if input.project_id.trim().is_empty() || input.title.trim().is_empty() {
            return Err(RuntimeError::InvalidInput(
                "project and work title are required",
            ));
        }
        if input.kind == WorkKind::Epic && input.parent_epic_id.is_some() {
            return Err(RuntimeError::InvalidInput("an epic cannot have a parent"));
        }
        if let Some(parent_id) = input.parent_epic_id {
            let parent = fetch_work(tx, parent_id)?;
            if parent.kind != WorkKind::Epic
                || parent.project_id != input.project_id
                || parent.workspace != Path::new(workspace)
            {
                return Err(RuntimeError::InvalidInput(
                    "parent must be an epic in the same project and workspace",
                ));
            }
        }
        tx.execute(
            "INSERT INTO work_items (project_id, workspace, kind, parent_epic_id, title, rank)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                input.project_id,
                workspace,
                input.kind,
                input.parent_epic_id.map(|id| id.0),
                input.title,
                input.rank,
            ],
        )?;
        fetch_work(tx, WorkId(tx.last_insert_rowid()))
    }

    pub fn work(&self, id: WorkId) -> Result<WorkItem, RuntimeError> {
        self.read(|connection| fetch_work(connection, id))
    }

    pub fn project_work(&self, project_id: &str) -> Result<Vec<WorkItem>, RuntimeError> {
        self.read(|connection| {
            let sql = format!("{WORK_SELECT} WHERE project_id = ?1 ORDER BY rank, id");
            let mut statement = connection.prepare(&sql)?;
            let rows = statement.query_map([project_id], read_work)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn sessions(&self, work_id: WorkId) -> Result<Vec<Session>, RuntimeError> {
        self.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT id, phase, provider, native_id
                 FROM sessions WHERE work_id = ?1 ORDER BY id",
            )?;
            let rows = statement.query_map([work_id.0], |row| {
                Ok(Session {
                    id: SessionId(row.get(0)?),
                    work_id,
                    phase: row.get(1)?,
                    provider: row.get(2)?,
                    native_id: row.get(3)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn attempts(&self, session_id: SessionId) -> Result<Vec<Attempt>, RuntimeError> {
        self.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT id, epoch, state FROM attempts WHERE session_id = ?1 ORDER BY epoch",
            )?;
            let rows = statement.query_map([session_id.0], |row| {
                Ok(Attempt {
                    id: AttemptId(row.get(0)?),
                    session_id,
                    epoch: row.get(1)?,
                    state: row.get(2)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub(crate) fn read<T>(
        &self,
        op: impl FnOnce(&Connection) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        op(&self.connect()?)
    }

    pub(crate) fn write<T>(
        &self,
        op: impl FnOnce(&Transaction<'_>) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let mut connection = self.connect()?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = op(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    fn connect(&self) -> Result<Connection, RuntimeError> {
        let connection = Connection::open(&self.database)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(connection)
    }
}

const WORK_SELECT: &str = "SELECT id, project_id, workspace, kind, parent_epic_id, title,
                                  rank, lane, phase, version, current_revision_id,
                                  current_contract_id FROM work_items";

fn fetch_work(connection: &Connection, id: WorkId) -> Result<WorkItem, RuntimeError> {
    let sql = format!("{WORK_SELECT} WHERE id = ?1");
    connection
        .query_row(&sql, [id.0], read_work)
        .optional()?
        .ok_or(RuntimeError::NotFound("work item"))
}

fn read_work(row: &Row<'_>) -> rusqlite::Result<WorkItem> {
    Ok(WorkItem {
        id: WorkId(row.get(0)?),
        project_id: row.get(1)?,
        workspace: PathBuf::from(row.get::<_, String>(2)?),
        kind: row.get(3)?,
        parent_epic_id: row.get::<_, Option<i64>>(4)?.map(WorkId),
        title: row.get(5)?,
        rank: row.get(6)?,
        lane: row.get(7)?,
        phase: row.get(8)?,
        version: row.get(9)?,
        current_revision_id: row.get::<_, Option<i64>>(10)?.map(RevisionId),
        current_contract_id: row.get::<_, Option<i64>>(11)?.map(ContractId),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_membership_and_separate_session_attempt_states_survive_reopen() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join(crate::brand::DB_FILE);
        let (epic, child, standalone, session_id) = {
            let store = RuntimeStore::open(&db).unwrap();
            let item = |kind, parent_epic_id, title, rank| {
                store
                    .create_work(NewWork {
                        project_id: "demo",
                        workspace: root.path(),
                        kind,
                        parent_epic_id,
                        title,
                        rank,
                    })
                    .unwrap()
            };
            let epic = item(WorkKind::Epic, None, "Release", 10);
            let child = item(WorkKind::Task, Some(epic.id), "Test", 12);
            let standalone = item(WorkKind::Task, None, "Triage", 1);

            // The scheduler owns these writes. Populate its state independently
            // from the board rows to verify persistence of all three dimensions.
            let session_id = store
                .write(|tx| {
                    tx.execute(
                        "UPDATE work_items SET phase = 'planning' WHERE id = ?1",
                        [epic.id.0],
                    )?;
                    tx.execute(
                        "INSERT INTO sessions (work_id, phase, provider, native_id)
                         VALUES (?1, 'planning', 'codex', 'native-plan')",
                        [epic.id.0],
                    )?;
                    let id = tx.last_insert_rowid();
                    tx.execute(
                        "INSERT INTO attempts (session_id, epoch, state, owner_token)
                         VALUES (?1, 1, 'failed', 'owner-1'), (?1, 2, 'running', 'owner-2')",
                        [id],
                    )?;
                    Ok(SessionId(id))
                })
                .unwrap();
            (epic, child, standalone, session_id)
        };

        let store = RuntimeStore::open(&db).unwrap();
        let work = store.project_work("demo").unwrap();
        assert_eq!(
            work.iter().map(|item| item.id).collect::<Vec<_>>(),
            vec![standalone.id, epic.id, child.id]
        );
        assert_eq!(work[1].lane, BoardLane::Backlog);
        assert_eq!(work[1].phase, WorkPhase::Planning);
        assert_eq!(work[2].parent_epic_id, Some(epic.id));
        assert_eq!(work[0].parent_epic_id, None);

        let sessions = store.sessions(epic.id).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].phase, SessionPhase::Planning);
        assert_eq!(sessions[0].native_id.as_deref(), Some("native-plan"));
        let attempts = store.attempts(session_id).unwrap();
        assert_eq!(attempts.len(), 2);
        assert_eq!(attempts[0].state, AttemptState::Failed);
        assert_eq!(attempts[1].state, AttemptState::Running);
        assert_eq!(attempts[1].epoch, 2);
    }

    #[test]
    fn foreign_databases_are_left_untouched() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("other.db");
        let connection = Connection::open(&db).unwrap();
        connection
            .execute("CREATE TABLE foreign_rows (value INTEGER)", [])
            .unwrap();
        assert!(matches!(
            RuntimeStore::open(&db),
            Err(RuntimeError::ForeignDatabase)
        ));
        let application_id: i64 = connection
            .pragma_query_value(None, "application_id", |row| row.get(0))
            .unwrap();
        assert_eq!(application_id, 0);
    }

    #[test]
    fn a_new_database_is_stamped_and_one_at_another_version_is_refused_untouched() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join(crate::brand::DB_FILE);
        RuntimeStore::open(&db).unwrap();
        let connection = Connection::open(&db).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);

        connection
            .pragma_update(None, "user_version", SCHEMA_VERSION - 1)
            .unwrap();
        let error = RuntimeStore::open(&db).unwrap_err();
        assert!(matches!(error, RuntimeError::UnsupportedSchema(v) if v == SCHEMA_VERSION - 1));
        assert!(
            error.to_string().contains("move the database aside"),
            "{error}"
        );
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION - 1);
    }
}
