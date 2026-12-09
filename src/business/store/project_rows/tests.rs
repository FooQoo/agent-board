use super::*;
use chrono::{TimeZone, Utc};

fn row(id: &str, name: &str) -> ProjectRecord {
    ProjectRecord {
        id: id.parse().unwrap(),
        name: name.to_string(),
        created_at: Utc.with_ymd_and_hms(2026, 12, 9, 1, 0, 0).unwrap(),
        next_task_id: 1,
        default_epics_seeded: false,
        next_question_id: 1,
        release_version: None,
    }
}

const A: &str = "0123456789abcdef0123456789abcdef";
const B: &str = "fedcba9876543210fedcba9876543210";

fn revision(shared: &Path, id: &str) -> i64 {
    connection(shared)
        .unwrap()
        .query_row(
            "SELECT revision FROM board_revisions WHERE project_id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn rows_round_trip_and_every_write_bumps_the_revision() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let mut a = row(A, "Alpha");
    insert(&shared, &a).unwrap();
    assert!(root.path().join(crate::brand::DB_FILE).is_file());
    assert_eq!(read(&shared, &a.id).unwrap(), Some(a.clone()));
    assert_eq!(revision(&shared, A), 1);

    a.next_task_id = 7;
    a.release_version = Some("v1.0.0".into());
    update(&shared, &a).unwrap();
    assert_eq!(read(&shared, &a.id).unwrap(), Some(a.clone()));
    assert_eq!(revision(&shared, A), 2);

    delete(&shared, &a.id).unwrap();
    assert_eq!(read(&shared, &a.id).unwrap(), None);
    assert_eq!(revision(&shared, A), 3);
}

#[test]
fn a_taken_name_is_refused_on_insert_and_on_update() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    insert(&shared, &row(A, "Alpha")).unwrap();
    assert!(matches!(
        insert(&shared, &row(B, "Alpha")),
        Err(CliError::ProjectNameExists { name }) if name == "Alpha"
    ));
    insert(&shared, &row(B, "Beta")).unwrap();
    assert!(matches!(
        update(&shared, &row(B, "Alpha")),
        Err(CliError::ProjectNameExists { .. })
    ));
    assert_eq!(all(&shared).unwrap().len(), 2);
}

#[test]
fn updating_a_missing_row_is_project_not_found() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    assert!(matches!(
        update(&shared, &row(A, "Alpha")),
        Err(CliError::ProjectNotFound { .. })
    ));
}
