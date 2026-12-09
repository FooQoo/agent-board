//! The serve-side index and the file watcher (AC-3, AC-9, U3-1, U3-3, U3-4).
//! Each test writes into a temporary shared folder from outside the store, the
//! way an agent editing TASK.md does, and checks what the index and the
//! `changed` broadcast report.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use board_core::business::store::FileStore;
use board_core::business::store::index::{ProjectEntry, ProjectIndex};
use board_core::business::store::layout;
use board_core::business::store::projection::ChangeSet;
use board_core::business::store::watch::Watch;
use board_core::domain::{Actor, Assignee, NewTask, ProjectId};
use board_core::foundation::lock::{WRITE_LOCK_WAIT, WriteLock};
use chrono::{TimeZone, Utc};
use tokio::sync::broadcast;

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 10, 0, 0, 0).unwrap()
}

struct Fixture {
    _root: tempfile::TempDir,
    shared: PathBuf,
    project: ProjectId,
    index: Arc<RwLock<ProjectIndex>>,
    changed: broadcast::Receiver<ChangeSet>,
    _watch: Watch,
}

impl Fixture {
    /// One project with one task, the index started on the folder, and a
    /// receiver for the `changed` broadcast.
    async fn start() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let store = FileStore::open(&shared);
        let project = store.create_project("Alpha", now()).unwrap().id;
        store
            .create_task(
                &project,
                NewTask {
                    title: "First".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                now(),
            )
            .unwrap();
        let index = Arc::new(RwLock::new(ProjectIndex::default()));
        let (sender, changed) = broadcast::channel(16);
        let (watch, _reloader) = Watch::start(&shared, index.clone(), sender).unwrap();
        Fixture {
            _root: root,
            shared,
            project,
            index,
            changed,
            _watch: watch,
        }
    }

    fn task_md(&self) -> PathBuf {
        self.shared
            .join("projects")
            .join(self.project.as_str())
            .join("tasks/1/TASK.md")
    }

    /// Wait up to `limit` for one `changed`; true when it arrived.
    async fn changed_within(&mut self, limit: Duration) -> bool {
        matches!(
            tokio::time::timeout(limit, self.changed.recv()).await,
            Ok(Ok(_))
        )
    }

    /// Drain every `changed` that is already queued.
    fn drain(&mut self) {
        while self.changed.try_recv().is_ok() {}
    }
}

fn body(title: &str) -> String {
    format!(
        "## 作業内容\n\n{title}\n\n## 完了条件と確認結果\n\n- [ ] AC-1. 作業する\n  - 確認結果: 未確認\n  - 根拠: 未記入\n  - 調整役の確認: 未確認\n\n## 実行記録\n\n"
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_external_save_of_task_md_is_seen_without_any_notify() {
    let mut fx = Fixture::start().await;
    fs::write(fx.task_md(), body("Edited outside the store")).unwrap();
    assert!(
        fx.changed_within(Duration::from_secs(3)).await,
        "no changed event after an external save"
    );
    let index = fx.index.read().unwrap();
    match index.entry(&fx.project).unwrap() {
        ProjectEntry::Ready { view, .. } => {
            assert!(
                view.tasks[0]
                    .description
                    .contains("Edited outside the store")
            );
        }
        other => panic!("expected a ready project, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn saving_the_same_content_again_sends_no_changed_event() {
    let mut fx = Fixture::start().await;
    let text = body("Same content");
    fs::write(fx.task_md(), &text).unwrap();
    assert!(fx.changed_within(Duration::from_secs(3)).await);
    fx.drain();

    // Same bytes again: the version is a content hash, so nothing changed. The task's updated
    // time is the file's modification time in whole seconds, so a second save that lands in the
    // next second is a real change. Put the first save's modification time back to test only the
    // content, which is what this test is about.
    let saved_at = fs::metadata(fx.task_md()).unwrap().modified().unwrap();
    fs::write(fx.task_md(), &text).unwrap();
    fs::File::options()
        .write(true)
        .open(fx.task_md())
        .unwrap()
        .set_modified(saved_at)
        .unwrap();
    assert!(
        !fx.changed_within(Duration::from_millis(1200)).await,
        "a save of identical content must not announce a change"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn temporary_files_internal_folder_and_readme_do_not_reload_the_project() {
    let mut fx = Fixture::start().await;
    fx.drain();
    let dir = fx.task_md().parent().unwrap().to_path_buf();
    let project_dir = fx.shared.join("projects").join(fx.project.as_str());

    fs::write(dir.join(".TASK.md.tmp-0123456789abcdef"), "half written").unwrap();
    fs::write(project_dir.join("README.md"), "# edited readme").unwrap();
    fs::create_dir_all(project_dir.join(".internal")).unwrap();
    fs::write(project_dir.join(".internal/write.lock"), "").unwrap();
    assert!(
        !fx.changed_within(Duration::from_millis(1200)).await,
        "only canonical files may announce a change"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_defective_project_row_is_invalid_and_recovers_when_fixed() {
    let mut fx = Fixture::start().await;
    // Another process changes the row and bumps the project's revision, as every board write
    // does; the database follower reloads the project.
    let database = fx.shared.parent().unwrap().join(board_core::brand::DB_FILE);
    let project = fx.project.clone();
    let write_name = move |name: &str| {
        let db = rusqlite::Connection::open(&database).unwrap();
        db.execute(
            "UPDATE board_projects SET name = ?2 WHERE id = ?1",
            [project.as_str(), name],
        )
        .unwrap();
        db.execute(
            "INSERT INTO board_revisions (project_id, revision) VALUES (?1, 1)
             ON CONFLICT (project_id) DO UPDATE SET revision = revision + 1",
            [project.as_str()],
        )
        .unwrap();
    };
    let good = "Alpha".to_string();
    write_name(" spaced ");
    assert!(fx.changed_within(Duration::from_secs(3)).await);
    {
        let index = fx.index.read().unwrap();
        match index.entry(&fx.project).unwrap() {
            ProjectEntry::Invalid { error, .. } => {
                assert_eq!(error.code(), "file_invalid");
            }
            other => panic!("expected an invalid project, got {other:?}"),
        }
    }
    fx.drain();

    write_name(&good);
    assert!(fx.changed_within(Duration::from_secs(3)).await);
    let index = fx.index.read().unwrap();
    assert!(matches!(
        index.entry(&fx.project).unwrap(),
        ProjectEntry::Ready { .. }
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reload_blocked_by_a_writer_keeps_the_board_and_reads_again_after_the_writer() {
    let mut fx = Fixture::start().await;
    fx.drain();
    let project_dir = fx.shared.join("projects").join(fx.project.as_str());
    let lock = WriteLock::acquire(&layout::write_lock(&project_dir)).unwrap();
    // The save is seen while the lock is held, and its reload gives up after the wait.
    fs::write(fx.task_md(), body("Saved by the writer")).unwrap();
    tokio::time::sleep(WRITE_LOCK_WAIT + Duration::from_secs(1)).await;
    {
        let index = fx.index.read().unwrap();
        match index.entry(&fx.project).unwrap() {
            ProjectEntry::Ready { view, .. } => {
                assert!(!view.tasks[0].description.contains("Saved by the writer"));
            }
            other => panic!("the last read must stay readable, got {other:?}"),
        }
    }

    // Letting go changes no file, and the project is still read again.
    drop(lock);
    assert!(
        fx.changed_within(Duration::from_secs(5)).await,
        "no reload after the writer let go"
    );
    let index = fx.index.read().unwrap();
    match index.entry(&fx.project).unwrap() {
        ProjectEntry::Ready { view, .. } => {
            assert!(view.tasks[0].description.contains("Saved by the writer"));
        }
        other => panic!("expected a ready project, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_is_announced_once_for_a_burst_of_writes() {
    let mut fx = Fixture::start().await;
    fx.drain();
    for n in 0..10 {
        fs::write(fx.task_md(), body(&format!("burst {n}"))).unwrap();
    }
    assert!(fx.changed_within(Duration::from_secs(3)).await);
    assert!(
        !fx.changed_within(Duration::from_millis(1200)).await,
        "a burst within the debounce window must be one announcement"
    );
    let index = fx.index.read().unwrap();
    match index.entry(&fx.project).unwrap() {
        ProjectEntry::Ready { view, .. } => {
            assert!(view.tasks[0].description.contains("burst 9"));
        }
        other => panic!("expected a ready project, got {other:?}"),
    }
}

#[test]
fn the_catalog_version_is_a_32_digit_lowercase_hex_string() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let store = FileStore::open(&shared);
    store.create_project("Alpha", now()).unwrap();
    let mut index = ProjectIndex::default();
    index.reload_all(&shared).unwrap();
    let version = index.catalog_version();
    assert_eq!(version.len(), 32);
    assert!(
        version
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    );
}

#[test]
fn reloading_without_changes_keeps_the_catalog_version() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let store = FileStore::open(&shared);
    store.create_project("Alpha", now()).unwrap();
    let mut index = ProjectIndex::default();
    assert!(index.reload_all(&shared).unwrap());
    assert!(!index.reload_all(&shared).unwrap());
}

#[test]
fn a_project_folder_that_is_deleted_leaves_the_index() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let store = FileStore::open(&shared);
    let project = store.create_project("Alpha", now()).unwrap().id;
    let mut index = ProjectIndex::default();
    index.reload_all(&shared).unwrap();
    store.delete_project(&project).unwrap();
    assert!(index.reload_all(&shared).unwrap());
    assert!(index.entry(&project).is_none());
}

/// Wait up to five seconds for `check` to hold on the project's read view.
async fn view_holds(
    fx: &Fixture,
    check: impl Fn(&board_core::business::store::reader::ProjectSnapshot) -> bool,
) -> bool {
    for _ in 0..50 {
        {
            let index = fx.index.read().unwrap();
            if let Some(ProjectEntry::Ready { view, .. }) = index.entry(&fx.project)
                && check(view)
            {
                return true;
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_task_placed_without_acceptance_is_registered_only_once_it_lists_one() {
    let fx = Fixture::start().await;
    let project_dir = fx.shared.join("projects").join(fx.project.as_str());
    let source = project_dir.join("tasks/1/task.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&task_record::read(&source).unwrap()).unwrap();
    let map = json.as_object_mut().unwrap();
    map.remove("contentDigest");
    map.remove("acceptanceDigest");
    map.insert("id".into(), 7.into());
    map.insert("title".into(), "Placed".into());
    let dir = project_dir.join("tasks/7");
    fs::create_dir_all(&dir).unwrap();
    task_record::write(dir.join("task.json"), serde_json::to_vec(&json).unwrap()).unwrap();
    fs::write(
        dir.join("TASK.md"),
        "---\nacceptance: []\n---\n\nNo conditions.\n",
    )
    .unwrap();

    // The watcher reads it, and leaves it off the board with the reason.
    assert!(
        view_holds(&fx, |view| view.problems.iter().any(|p| {
            p.file.ends_with("tasks/7/TASK.md")
                && p.reason == board_core::business::store::reader::UNREGISTERED_REASON
        }))
        .await,
        "the placed task is not reported"
    );
    assert!(view_holds(&fx, |view| view.tasks.iter().all(|t| t.id != 7)).await);

    // A registered task that loses its conditions stays on the board.
    fs::write(fx.task_md(), "No conditions any more.\n").unwrap();
    assert!(
        view_holds(&fx, |view| view.tasks.iter().any(
            |t| t.id == 1 && t.description.contains("No conditions any more")
        ))
        .await
    );

    // Saving one valid condition registers it.
    fs::write(
        dir.join("TASK.md"),
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nFixed.\n",
    )
    .unwrap();
    assert!(
        view_holds(&fx, |view| view.tasks.iter().any(|t| t.id == 7)
            && view.problems.iter().all(|p| {
                p.reason != board_core::business::store::reader::UNREGISTERED_REASON
            }))
        .await,
        "the fixed task is not registered"
    );
}

#[path = "support/task_record.rs"]
mod task_record;
