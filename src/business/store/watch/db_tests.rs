use super::*;
use crate::business::store::file_intents::bump_revision;
use crate::foundation::database;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";

fn bump(path: &Path, project: &str) {
    database::write(path, |tx| {
        bump_revision(tx, project).map_err(|_| database::DatabaseError::Foreign)
    })
    .unwrap();
}

#[test]
fn a_missing_database_reports_nothing_and_is_not_created() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agboard.db");
    let mut follower = Follower::default();
    assert!(follower.poll(&path).is_empty());
    assert!(!path.exists());
}

#[test]
fn the_first_check_is_the_baseline_and_later_writes_name_their_project() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agboard.db");
    database::open(&path).unwrap();
    bump(&path, PROJECT);
    let mut follower = Follower::default();
    assert!(
        follower.poll(&path).is_empty(),
        "the baseline reports nothing"
    );
    assert!(
        follower.poll(&path).is_empty(),
        "nothing was committed since"
    );

    bump(&path, OTHER);
    let changed = follower.poll(&path);
    assert_eq!(
        changed,
        vec![Target::Project(ProjectId::from_str(OTHER).unwrap())]
    );
    assert!(follower.poll(&path).is_empty());

    bump(&path, PROJECT);
    bump(&path, PROJECT);
    assert_eq!(
        follower.poll(&path),
        vec![Target::Project(ProjectId::from_str(PROJECT).unwrap())]
    );

    // A write of the summaries moves the summary revision, which is announced, not reloaded.
    bump(&path, &format!("{PROJECT}/notify"));
    assert_eq!(
        follower.poll(&path),
        vec![Target::Notify(ProjectId::from_str(PROJECT).unwrap())]
    );
}

#[test]
fn a_commit_that_moves_no_revision_reports_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agboard.db");
    database::open(&path).unwrap();
    let mut follower = Follower::default();
    follower.poll(&path);
    // A write to another table, as the run engine makes.
    database::write(&path, |tx| {
        tx.execute(
            "INSERT INTO board_worktree_settings (id, max_worktrees) VALUES (1, 3)
             ON CONFLICT (id) DO UPDATE SET max_worktrees = 3",
            [],
        )
        .map(drop)
        .map_err(database::DatabaseError::from)
    })
    .unwrap();
    assert!(follower.poll(&path).is_empty());
}
