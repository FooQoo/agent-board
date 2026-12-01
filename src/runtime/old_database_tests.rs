//! A database file written before the scheduler tables dropped their fixed provider list is
//! migrated without losing a row, and then takes a provider registered by the user.

use std::path::Path;

use rusqlite::Connection;

use super::scheduler::{ExternalId, Provider, SchedulerStore};
use super::{APPLICATION_ID, MIGRATIONS, RuntimeStore, WorkId};

/// The schema as it was before the migration that lifted the fixed provider list: the database
/// file of an older version.
fn write_old_database(path: &Path) {
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    let lifted = MIGRATIONS
        .iter()
        .position(|migration| *migration == include_str!("scheduler_providers.sql"))
        .unwrap();
    let old = &MIGRATIONS[..lifted];
    for (migration, version) in old.iter().zip(1_i64..) {
        connection.execute_batch(migration).unwrap();
        connection
            .pragma_update(None, "user_version", version)
            .unwrap();
    }
    for id in 1..=2 {
        connection
            .execute(
                "INSERT INTO work_items (project_id, workspace, kind, title, rank)
                 VALUES ('demo', '/tmp/ws', 'task', ?1, ?2)",
                rusqlite::params![format!("Old {id}"), id],
            )
            .unwrap();
    }
    connection
        .execute_batch(
            "INSERT INTO scheduler_work (work_id, provider, planning_authorized, waiting_reason, retry_at, retry_count)
                 VALUES (1, 'codex', 1, 'retry_wait', 500, 2), (2, 'claude_code', 0, NULL, NULL, 0);
             INSERT INTO scheduler_provider_wait (provider, retry_at) VALUES ('claude_code', 900);",
        )
        .unwrap();
    // The old tables refuse any other provider: that is what the migration lifts.
    assert!(
        connection
            .execute(
                "INSERT INTO scheduler_provider_wait (provider, retry_at) VALUES ('external:x', 1)",
                [],
            )
            .is_err()
    );
}

/// A row of `scheduler_work`: the work, provider, planning flag, wait reason, retry time and count.
type WorkRow = (i64, String, i64, Option<String>, Option<i64>, i64);

#[test]
fn an_old_database_keeps_its_rows_and_takes_an_external_provider() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(crate::brand::DB_FILE);
    write_old_database(&path);

    let store = RuntimeStore::open(&path).unwrap();
    let rows: Vec<WorkRow> = store
        .read(|c| {
            let mut statement = c.prepare(
                "SELECT work_id, provider, planning_authorized, waiting_reason, retry_at, retry_count
                 FROM scheduler_work ORDER BY work_id",
            )?;
            let rows = statement.query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
            })?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap();
    assert_eq!(
        rows,
        vec![
            (
                1,
                "codex".into(),
                1,
                Some("retry_wait".into()),
                Some(500),
                2
            ),
            (2, "claude_code".into(), 0, None, None, 0),
        ]
    );
    let waits: Vec<(String, i64)> = store
        .read(|c| {
            let mut statement =
                c.prepare("SELECT provider, retry_at FROM scheduler_provider_wait")?;
            let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap();
    assert_eq!(waits, vec![("claude_code".to_owned(), 900)]);

    let external = Provider::External(ExternalId::new("example-agent"));
    let scheduler = SchedulerStore::new(store.clone());
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO work_items (project_id, workspace, kind, title, rank)
                 VALUES ('demo', '/tmp/ws', 'task', 'New', 3)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    scheduler
        .configure_work(WorkId(3), external, false)
        .unwrap();
    let provider: String = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT provider FROM scheduler_work WHERE work_id = 3",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(provider, "external:example-agent");
    assert_eq!(Provider::parse(&provider).unwrap(), external);

    // Opening again runs no migration twice.
    drop(store);
    let again = RuntimeStore::open(&path).unwrap();
    assert!(again.work(WorkId(1)).is_ok());
}
