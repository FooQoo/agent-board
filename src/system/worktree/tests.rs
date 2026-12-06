// file-size: allow (a test module: each case builds a real temporary git repository)
use std::path::Path;
use std::process::Command;

use super::exec::parse_list;
use super::git::{self, Git};
use super::*;

fn sh(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

pub(crate) fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    sh(dir, &["init", "-q", "-b", "main"]);
    sh(dir, &["config", "user.name", "Test"]);
    sh(dir, &["config", "user.email", "test@example.com"]);
    sh(dir, &["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    sh(dir, &["add", "."]);
    sh(dir, &["commit", "-q", "-m", "first"]);
}

struct Fixture {
    _tmp: tempfile::TempDir,
    repo: PathBuf,
    manager: WorktreeManager,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let repo = base.join("repo");
    init_repo(&repo);
    let store = RuntimeStore::open(&base.join(crate::brand::DB_FILE)).unwrap();
    let manager = WorktreeManager::new(store, &base).unwrap();
    Fixture {
        _tmp: tmp,
        repo,
        manager,
    }
}

#[test]
fn branch_names_are_ascii_slugs_of_at_most_forty_characters() {
    assert_eq!(
        branch_name(7, "Add a Worktree Manager!"),
        "agboard/t7-add-a-worktree-manager"
    );
    assert_eq!(branch_name(7, "日本語のタイトル"), "agboard/t7");
    assert_eq!(branch_name(7, "  --Fix: a/b--  "), "agboard/t7-fix-a-b");
    let long = branch_name(1, &"word ".repeat(30));
    let slug = long.strip_prefix("agboard/t1-").unwrap();
    assert!(slug.len() <= 40 && !slug.ends_with('-'), "{slug}");
}

#[test]
fn an_epics_run_key_names_its_own_worktree_and_branch() {
    assert_eq!(branch_name(-3, "Run it"), "agboard/e3-run-it");
    assert_eq!(branch_name(-3, "日本語"), "agboard/e3");
}

#[test]
fn ensure_is_idempotent_and_locks_the_worktree() {
    let f = fixture();
    let first = f
        .manager
        .ensure_worktree("p1", 3, "Add login", &f.repo)
        .unwrap();
    assert_eq!(first.mode, Mode::Worktree);
    assert_eq!(first.state, State::Ready);
    assert_eq!(first.branch, "agboard/t3-add-login");
    assert_eq!(first.path, f.manager.root().join("p1").join("t3"));
    assert!(first.path.join("a.txt").is_file());
    assert_eq!(first.base_sha, sh(&f.repo, &["rev-parse", "HEAD"]));
    let listed = f.manager.list(&f.repo).unwrap();
    let mine = listed
        .iter()
        .find(|w| w.path == first.path)
        .expect("listed");
    assert!(mine.locked);
    assert_eq!(mine.branch.as_deref(), Some("agboard/t3-add-login"));
    let second = f
        .manager
        .ensure_worktree("p1", 3, "Add login", &f.repo)
        .unwrap();
    assert_eq!(second, first);
}

#[test]
fn new_and_reused_worktrees_ignore_scratch_files_via_the_common_exclude() {
    let f = fixture();
    let exclude = f.repo.join(".git/info/exclude");
    // Preserve a user's existing rule even when it has no trailing newline.
    let original = "/local-note";
    std::fs::write(&exclude, original).unwrap();
    let worktree = f
        .manager
        .ensure_worktree("p1", 3, "Scratch", &f.repo)
        .unwrap();
    let scratch_dir = worktree.path.join(".agboard-scratch");
    assert!(scratch_dir.is_dir());
    let entry = "/.agboard-scratch/";
    let expected = format!("{original}\n{entry}\n");
    assert_eq!(std::fs::read_to_string(&exclude).unwrap(), expected);

    // Model a worktree created by a version that had no scratch support.
    std::fs::remove_dir(&scratch_dir).unwrap();
    std::fs::write(&exclude, original).unwrap();
    for _ in 0..2 {
        let reused = f
            .manager
            .ensure_worktree("p1", 3, "Scratch", &f.repo)
            .unwrap();
        assert_eq!(reused, worktree);
        assert!(scratch_dir.is_dir());
    }
    assert_eq!(std::fs::read_to_string(&exclude).unwrap(), expected);
    std::fs::write(scratch_dir.join("notes.md"), "Temporary notes").unwrap();
    assert_eq!(
        sh(
            &worktree.path,
            &["check-ignore", ".agboard-scratch/notes.md"]
        ),
        ".agboard-scratch/notes.md"
    );
    sh(&worktree.path, &["add", "--all"]);
    assert!(sh(&worktree.path, &["diff", "--cached", "--name-only"]).is_empty());
}

#[test]
fn an_interrupted_creation_is_finished_on_the_existing_branch() {
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 4, "Retry me", &f.repo)
        .unwrap();
    // Simulate a crash after the branch was made but before the worktree was registered.
    let git = Git::new(&f.repo);
    git.unlock(&row.path).unwrap();
    git.remove_worktree(&row.path).unwrap();
    assert!(git.branch_exists(&row.branch));
    f.manager
        .store
        .set_worktree_state("p1", 4, State::Creating, None)
        .unwrap();
    let again = f
        .manager
        .ensure_worktree("p1", 4, "Retry me", &f.repo)
        .unwrap();
    assert_eq!(again.state, State::Ready);
    assert!(again.path.join("a.txt").is_file());
}

#[test]
fn a_deleted_folder_is_recreated() {
    let f = fixture();
    let row = f.manager.ensure_worktree("p1", 5, "Gone", &f.repo).unwrap();
    std::fs::remove_dir_all(&row.path).unwrap();
    let again = f.manager.ensure_worktree("p1", 5, "Gone", &f.repo).unwrap();
    assert!(again.path.join("a.txt").is_file());
}

#[test]
fn a_folder_that_is_not_a_repository_is_shared_with_a_reason() {
    let f = fixture();
    let plain = f.repo.parent().unwrap().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let row = f.manager.ensure_worktree("p1", 1, "x", &plain).unwrap();
    assert_eq!(row.mode, Mode::Shared);
    assert_eq!(row.path, plain);
    assert_eq!(row.reason, "the folder is not a git repository");
    assert_eq!(
        f.manager.ensure_worktree("p1", 1, "x", &plain).unwrap(),
        row
    );
}

#[test]
fn a_repository_without_commits_is_shared_with_a_reason() {
    let f = fixture();
    let empty = f.repo.parent().unwrap().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    sh(&empty, &["init", "-q", "-b", "main"]);
    let row = f.manager.ensure_worktree("p1", 2, "x", &empty).unwrap();
    assert_eq!(row.mode, Mode::Shared);
    assert_eq!(row.reason, "the repository has no commits");
}

#[test]
fn a_bare_repository_is_shared() {
    let f = fixture();
    let bare = f.repo.parent().unwrap().join("bare.git");
    sh(
        f.repo.parent().unwrap(),
        &[
            "clone",
            "-q",
            "--bare",
            f.repo.to_str().unwrap(),
            bare.to_str().unwrap(),
        ],
    );
    let row = f.manager.ensure_worktree("p1", 2, "x", &bare).unwrap();
    assert_eq!(row.mode, Mode::Shared);
    assert_eq!(row.reason, "the repository is bare");
}

#[test]
fn remove_deletes_a_clean_worktree_and_its_branch() {
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 6, "Clean", &f.repo)
        .unwrap();
    f.manager.remove("p1", 6).unwrap();
    assert!(!row.path.exists());
    assert!(!Git::new(&f.repo).branch_exists(&row.branch));
    let after = f.manager.store.worktree_of("p1", 6).unwrap().unwrap();
    assert_eq!(after.state, State::Removed);
}

#[test]
fn remove_refuses_a_dirty_tree() {
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 8, "Dirty", &f.repo)
        .unwrap();
    std::fs::write(row.path.join("new.txt"), "x").unwrap();
    let err = f.manager.remove("p1", 8).unwrap_err();
    assert!(
        matches!(err, WorktreeError::Refused(ref m) if m.contains("uncommitted")),
        "{err}"
    );
    assert!(row.path.join("new.txt").is_file());
    let after = f.manager.store.worktree_of("p1", 8).unwrap().unwrap();
    assert_eq!(after.state, State::Ready);
}

#[test]
fn remove_refuses_commits_that_are_not_pushed() {
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 9, "Ahead", &f.repo)
        .unwrap();
    sh(&row.path, &["config", "user.name", "Test"]);
    std::fs::write(row.path.join("b.txt"), "b").unwrap();
    sh(&row.path, &["add", "."]);
    sh(&row.path, &["commit", "-q", "-m", "work"]);
    let err = f.manager.remove("p1", 9).unwrap_err();
    assert!(
        matches!(err, WorktreeError::Refused(ref m) if m.contains("1 commit")),
        "{err}"
    );
    assert!(row.path.is_dir());
    assert!(Git::new(&f.repo).branch_exists(&row.branch));
}

#[test]
fn remove_allows_commits_that_a_remote_has() {
    let f = fixture();
    let remote = f.repo.parent().unwrap().join("remote.git");
    sh(
        f.repo.parent().unwrap(),
        &["init", "-q", "--bare", remote.to_str().unwrap()],
    );
    sh(
        &f.repo,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    let row = f
        .manager
        .ensure_worktree("p1", 10, "Pushed", &f.repo)
        .unwrap();
    sh(&row.path, &["config", "user.name", "Test"]);
    sh(&row.path, &["config", "user.email", "test@example.com"]);
    std::fs::write(row.path.join("b.txt"), "b").unwrap();
    sh(&row.path, &["add", "."]);
    sh(&row.path, &["commit", "-q", "-m", "work"]);
    sh(&row.path, &["push", "-q", "origin", &row.branch]);
    f.manager.remove("p1", 10).unwrap();
    assert!(!row.path.exists());
}

#[test]
fn orphans_are_reported_and_never_deleted() {
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 11, "Known", &f.repo)
        .unwrap();
    let stray = f.manager.root().join("p1").join("t99");
    std::fs::create_dir_all(&stray).unwrap();
    std::fs::write(stray.join("keep.txt"), "x").unwrap();
    assert_eq!(f.manager.orphans().unwrap(), vec![stray.clone()]);
    assert!(stray.join("keep.txt").is_file());
    assert!(row.path.is_dir());
}

#[test]
fn the_porcelain_list_is_parsed() {
    let out = "worktree /r\0HEAD abc\0branch refs/heads/main\0\0worktree /w\0HEAD def\0detached\0locked why\0prunable gone\0\0";
    let list = parse_list(out);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].branch.as_deref(), Some("main"));
    assert!(list[1].branch.is_none() && list[1].locked && list[1].prunable);
}

#[test]
fn the_installed_git_is_new_enough() {
    assert!(git::version().unwrap() >= git::MIN_GIT);
}

fn set_setup(f: &Fixture, project: &str, command: &str, seconds: i64, seed: &[&str]) {
    f.manager
        .store
        .set_worktree_project_settings(
            project,
            &ProjectWorktreeSettings {
                setup_command: command.to_owned(),
                setup_timeout_seconds: seconds,
                seed_paths: Some(seed.iter().map(|s| (*s).to_owned()).collect()),
            },
        )
        .unwrap();
}

#[test]
fn the_setup_command_runs_once_in_a_new_worktree_and_its_output_is_kept() {
    let f = fixture();
    set_setup(
        &f,
        "p1",
        "echo run >> setup-runs.txt; echo hello from setup",
        60,
        &[],
    );
    let row = f
        .manager
        .ensure_worktree("p1", 20, "Setup", &f.repo)
        .unwrap();
    assert_eq!(row.state, State::Ready);
    assert_eq!(row.setup_exit, Some(0));
    assert!(
        row.setup_log.contains("hello from setup"),
        "{}",
        row.setup_log
    );
    f.manager
        .ensure_worktree("p1", 20, "Setup", &f.repo)
        .unwrap();
    let runs = std::fs::read_to_string(row.path.join("setup-runs.txt")).unwrap();
    assert_eq!(runs.lines().count(), 1);
}

#[test]
fn a_failing_setup_fails_the_worktree_and_runs_again_on_the_next_start() {
    let f = fixture();
    set_setup(&f, "p1", "echo boom; exit 3", 60, &[]);
    let err = f
        .manager
        .ensure_worktree("p1", 21, "Bad", &f.repo)
        .unwrap_err();
    assert!(
        matches!(err, WorktreeError::Setup(ref m) if m.contains("exit 3") && m.contains("boom")),
        "{err}"
    );
    let row = f.manager.store.worktree_of("p1", 21).unwrap().unwrap();
    assert_eq!(row.state, State::Failed);
    assert_eq!(row.setup_exit, Some(3));
    set_setup(&f, "p1", "echo fixed", 60, &[]);
    let row = f.manager.ensure_worktree("p1", 21, "Bad", &f.repo).unwrap();
    assert_eq!(row.state, State::Ready);
    assert!(row.setup_log.contains("fixed"));
}

#[test]
fn a_setup_that_takes_too_long_is_stopped_with_its_children() {
    let f = fixture();
    set_setup(&f, "p1", "sleep 60 & wait", 1, &[]);
    let started = std::time::Instant::now();
    let err = f
        .manager
        .ensure_worktree("p1", 22, "Slow", &f.repo)
        .unwrap_err();
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    assert!(
        matches!(err, WorktreeError::Setup(ref m) if m.contains("stopped")),
        "{err}"
    );
}

#[test]
fn ignored_folders_are_seeded_from_the_project_folder() {
    let f = fixture();
    std::fs::write(f.repo.join(".gitignore"), "node_modules/\n").unwrap();
    sh(&f.repo, &["add", ".gitignore"]);
    sh(&f.repo, &["commit", "-q", "-m", "ignore"]);
    std::fs::create_dir_all(f.repo.join("node_modules/pkg")).unwrap();
    std::fs::write(f.repo.join("node_modules/pkg/index.js"), "1").unwrap();
    set_setup(&f, "p1", "", 60, &["node_modules", "missing-dir"]);
    let row = f
        .manager
        .ensure_worktree("p1", 23, "Seed", &f.repo)
        .unwrap();
    assert!(row.path.join("node_modules/pkg/index.js").is_file());
    assert!(
        row.setup_log.contains("seeded node_modules"),
        "{}",
        row.setup_log
    );
    assert!(!row.path.join("missing-dir").exists());
    // Editing the copy never changes the original.
    std::fs::write(row.path.join("node_modules/pkg/index.js"), "2").unwrap();
    assert_eq!(
        std::fs::read_to_string(f.repo.join("node_modules/pkg/index.js")).unwrap(),
        "1"
    );
}

#[test]
fn unsafe_seed_paths_and_bad_settings_are_refused() {
    let f = fixture();
    for bad in ["../outside", "/etc", ""] {
        let result = f.manager.store.set_worktree_project_settings(
            "p1",
            &ProjectWorktreeSettings {
                setup_command: String::new(),
                setup_timeout_seconds: 60,
                seed_paths: Some(vec![bad.to_owned()]),
            },
        );
        assert!(result.is_err(), "{bad:?}");
    }
    assert!(f.manager.store.set_worktree_limit(Some(0)).is_err());
}

#[test]
fn by_default_there_is_no_worktree_limit_and_a_limit_a_person_sets_makes_a_card_wait() {
    let f = fixture();
    assert_eq!(f.manager.store.worktree_limit().unwrap(), None);
    for task in 20..28 {
        f.manager
            .ensure_worktree("p1", task, "Many", &f.repo)
            .unwrap();
    }
    for task in 20..28 {
        f.manager.remove("p1", task).unwrap();
    }
    f.manager.store.set_worktree_limit(Some(1)).unwrap();
    assert_eq!(f.manager.store.worktree_limit().unwrap(), Some(1));
    let first = f.manager.ensure_worktree("p1", 30, "One", &f.repo).unwrap();
    let err = f
        .manager
        .ensure_worktree("p1", 31, "Two", &f.repo)
        .unwrap_err();
    assert!(
        matches!(err, WorktreeError::Limit(ref m) if m.contains("1 of 1")),
        "{err}"
    );
    assert!(f.manager.store.worktree_of("p1", 31).unwrap().is_none());
    // A worktree that is retained and clean is given up for the waiting card.
    f.manager
        .store
        .set_worktree_state("p1", 30, State::Retained, None)
        .unwrap();
    let second = f.manager.ensure_worktree("p1", 31, "Two", &f.repo).unwrap();
    assert_eq!(second.state, State::Ready);
    assert!(!first.path.exists());
    // The card that already has its worktree is never made to wait.
    f.manager.ensure_worktree("p1", 31, "Two", &f.repo).unwrap();
}

/// Gives the fixture's repository an empty bare remote named `origin`.
fn add_remote(f: &Fixture) -> PathBuf {
    let remote = f.repo.parent().unwrap().join("remote.git");
    sh(
        f.repo.parent().unwrap(),
        &["init", "-q", "--bare", remote.to_str().unwrap()],
    );
    sh(
        &f.repo,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    remote
}

fn commit_in(row: &Worktree, name: &str) {
    sh(&row.path, &["config", "user.name", "Test"]);
    sh(&row.path, &["config", "user.email", "test@example.com"]);
    std::fs::write(row.path.join(name), "x").unwrap();
    sh(&row.path, &["add", "."]);
    sh(&row.path, &["commit", "-q", "-m", name]);
}

#[test]
fn inspection_lists_what_a_removal_would_lose_and_discard_keeps_unpublished_commits() {
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 40, "Lose", &f.repo)
        .unwrap();
    assert_eq!(f.manager.inspect("p1", 40).unwrap().reason(), None);
    commit_in(&row, "saved.txt");
    std::fs::write(row.path.join("scratch.txt"), "y").unwrap();
    let seen = f.manager.inspect("p1", 40).unwrap();
    assert_eq!(seen.changes, vec!["?? scratch.txt".to_owned()]);
    assert_eq!(seen.unpublished_commits.len(), 1);
    assert!(seen.unpublished_commits[0].ends_with("saved.txt"));
    f.manager.discard("p1", 40).unwrap();
    assert!(!row.path.exists());
    // The commit is still on its branch.
    assert!(Git::new(&f.repo).branch_exists(&row.branch));
    let after = f.manager.store.worktree_of("p1", 40).unwrap().unwrap();
    assert_eq!(after.state, State::Removed);
}

#[test]
fn a_restart_repairs_retries_and_reports_without_deleting() {
    let f = fixture();
    let creating = f.manager.ensure_worktree("p1", 41, "A", &f.repo).unwrap();
    let missing = f.manager.ensure_worktree("p1", 42, "B", &f.repo).unwrap();
    let stale = f.manager.ensure_worktree("p1", 43, "C", &f.repo).unwrap();
    // 41: the creation never finished.
    let git = Git::new(&f.repo);
    git.unlock(&creating.path).unwrap();
    git.remove_worktree(&creating.path).unwrap();
    f.manager
        .store
        .set_worktree_state("p1", 41, State::Creating, None)
        .unwrap();
    // 42: the folder was deleted by hand.
    std::fs::remove_dir_all(&missing.path).unwrap();
    // 43: marked in use, but no run holds it.
    f.manager
        .store
        .set_worktree_state("p1", 43, State::InUse, None)
        .unwrap();
    let stray = f.manager.root().join("p1").join("t99");
    std::fs::create_dir_all(&stray).unwrap();
    let report = f.manager.reconcile().unwrap();
    assert_eq!(report.retried, vec![("p1".to_owned(), 41)]);
    assert_eq!(report.missing, vec![("p1".to_owned(), 42)]);
    assert_eq!(report.released, 1);
    assert_eq!(report.orphans, vec![stray.clone()]);
    assert!(stray.is_dir());
    let state = |task| {
        f.manager
            .store
            .worktree_of("p1", task)
            .unwrap()
            .unwrap()
            .state
    };
    assert_eq!(state(41), State::Ready);
    assert!(creating.path.join("a.txt").is_file());
    assert_eq!(state(42), State::Failed);
    assert_eq!(state(43), State::Ready);
    assert!(stale.path.is_dir());
    // The missing one is made again when its card runs.
    let again = f.manager.ensure_worktree("p1", 42, "B", &f.repo).unwrap();
    assert!(again.path.join("a.txt").is_file());
}

#[test]
fn a_finished_cards_worktree_whose_branch_is_in_main_goes_at_the_next_sweep() {
    use super::sweep::CardFate;
    let f = fixture();
    // A card that made no commit, and one whose commit was merged into main but never pushed.
    let empty = f
        .manager
        .ensure_worktree("p1", 46, "Empty", &f.repo)
        .unwrap();
    let merged = f
        .manager
        .ensure_worktree("p1", 47, "Merged", &f.repo)
        .unwrap();
    commit_in(&merged, "work.txt");
    sh(
        &f.repo,
        &["merge", "-q", "--no-ff", "-m", "merge", &merged.branch],
    );
    // Its card is still running: nothing goes.
    let busy = f
        .manager
        .ensure_worktree("p1", 48, "Busy", &f.repo)
        .unwrap();
    f.manager
        .store
        .set_worktree_state("p1", 48, State::InUse, None)
        .unwrap();
    let swept = f.manager.sweep(1000, |_, _| CardFate::Done).unwrap();
    assert_eq!(swept.removed.len(), 2, "{swept:?}");
    assert!(!empty.path.exists() && !merged.path.exists() && busy.path.is_dir());
    let git = Git::new(&f.repo);
    assert!(!git.branch_exists(&empty.branch) && !git.branch_exists(&merged.branch));
    assert_eq!(state_of(&f, 48), State::InUse);
}

#[test]
fn a_finished_cards_pushed_branch_that_is_not_in_main_is_kept_for_a_week_and_then_removed() {
    use super::sweep::{CardFate, RETENTION_SECONDS};
    let f = fixture();
    let remote = add_remote(&f);
    let row = f
        .manager
        .ensure_worktree("p1", 50, "Done", &f.repo)
        .unwrap();
    commit_in(&row, "work.txt");
    sh(
        &row.path,
        &["push", "-q", remote.to_str().unwrap(), &row.branch],
    );
    sh(&f.repo, &["fetch", "-q", "origin"]);
    let done = |_: &str, _: i64| CardFate::Done;
    let first = f.manager.sweep(1000, done).unwrap();
    assert_eq!(first.retained, 1);
    let kept = f.manager.store.worktree_of("p1", 50).unwrap().unwrap();
    assert_eq!(kept.state, State::Retained);
    assert_eq!(kept.retained_until, Some(1000 + RETENTION_SECONDS));
    assert!(kept.reason.contains("not in main"), "{}", kept.reason);
    assert!(f.manager.sweep(2000, done).unwrap().removed.is_empty());
    assert!(row.path.is_dir());
    // A card that is active again takes it back.
    f.manager.sweep(3000, |_, _| CardFate::Active).unwrap();
    let back = f.manager.store.worktree_of("p1", 50).unwrap().unwrap();
    assert_eq!((back.state, back.reason.as_str()), (State::Ready, ""));
    f.manager.sweep(4000, done).unwrap();
    let later = 4000 + RETENTION_SECONDS;
    let swept = f.manager.sweep(later, done).unwrap();
    assert_eq!(swept.removed.len(), 1);
    assert!(!row.path.exists());
}

#[test]
fn a_worktree_that_holds_unsaved_work_is_kept_with_its_reason_and_never_swept_away() {
    use super::sweep::{CardFate, RETENTION_SECONDS};
    let f = fixture();
    let dirty = f
        .manager
        .ensure_worktree("p1", 51, "Dirty", &f.repo)
        .unwrap();
    std::fs::write(dirty.path.join("wip.txt"), "x").unwrap();
    let ahead = f
        .manager
        .ensure_worktree("p1", 52, "Ahead", &f.repo)
        .unwrap();
    commit_in(&ahead, "work.txt");
    let report = f.manager.sweep(10, |_, _| CardFate::Done).unwrap();
    assert_eq!(report.kept.len(), 2);
    for task in [51, 52] {
        let row = f.manager.store.worktree_of("p1", task).unwrap().unwrap();
        assert_eq!(row.state, State::Retained);
        assert_eq!(row.retained_until, None);
        assert!(row.reason.starts_with("Kept: "), "{}", row.reason);
    }
    f.manager
        .sweep(10 + 10 * RETENTION_SECONDS, |_, _| CardFate::Done)
        .unwrap();
    assert!(dirty.path.join("wip.txt").is_file() && ahead.path.is_dir());
}

#[test]
fn the_worktree_of_a_deleted_card_goes_only_when_it_holds_nothing() {
    use super::sweep::CardFate;
    let f = fixture();
    let clean = f
        .manager
        .ensure_worktree("p1", 53, "Clean", &f.repo)
        .unwrap();
    let dirty = f
        .manager
        .ensure_worktree("p1", 54, "Dirty", &f.repo)
        .unwrap();
    std::fs::write(dirty.path.join("wip.txt"), "x").unwrap();
    let report = f.manager.sweep(10, |_, _| CardFate::Gone).unwrap();
    assert_eq!(report.removed.len(), 1);
    assert!(!clean.path.exists());
    assert!(dirty.path.join("wip.txt").is_file());
    let row = f.manager.store.worktree_of("p1", 54).unwrap().unwrap();
    assert_eq!(row.state, State::Retained);
}

#[test]
fn an_archived_cards_worktree_goes_only_when_it_holds_nothing() {
    use super::sweep::CardFate;
    let f = fixture();
    let clean = f
        .manager
        .ensure_worktree("p1", 58, "Clean", &f.repo)
        .unwrap();
    let dirty = f
        .manager
        .ensure_worktree("p1", 55, "Dirty", &f.repo)
        .unwrap();
    std::fs::write(dirty.path.join("wip.txt"), "x").unwrap();
    let ahead = f
        .manager
        .ensure_worktree("p1", 56, "Ahead", &f.repo)
        .unwrap();
    commit_in(&ahead, "work.txt");
    let report = f.manager.sweep(10, |_, _| CardFate::Archived).unwrap();
    assert_eq!(report.removed.len(), 1, "{report:?}");
    assert!(!clean.path.exists());
    // Unsaved work is kept with the reason, and nothing is lost.
    assert!(dirty.path.join("wip.txt").is_file() && ahead.path.is_dir());
    let row = f.manager.store.worktree_of("p1", 55).unwrap().unwrap();
    assert_eq!(row.state, State::Retained);
    assert!(row.reason.contains("archived"), "{}", row.reason);
    assert!(Git::new(&f.repo).branch_exists(&ahead.branch));
}

#[test]
fn a_worktree_locked_by_someone_else_is_kept_with_the_reason() {
    use super::sweep::CardFate;
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 57, "Locked", &f.repo)
        .unwrap();
    let path = row.path.to_str().unwrap();
    sh(&f.repo, &["worktree", "unlock", path]);
    sh(&f.repo, &["worktree", "lock", "--reason", "mine", path]);
    let report = f.manager.sweep(10, |_, _| CardFate::Archived).unwrap();
    assert!(report.removed.is_empty());
    assert!(row.path.is_dir());
    let kept = f.manager.store.worktree_of("p1", 57).unwrap().unwrap();
    assert_eq!(kept.state, State::Retained);
    assert!(
        kept.reason
            .contains("locked by someone other than the board (mine)"),
        "{}",
        kept.reason
    );
    assert!(f.manager.remove("p1", 57).is_err());
}

#[test]
fn a_linked_worktree_needs_its_git_folders_as_writable_roots() {
    use super::sandbox::{git_writable_roots, writable_roots_override};
    let f = fixture();
    let row = f
        .manager
        .ensure_worktree("p1", 12, "Roots", &f.repo)
        .unwrap();
    let roots = git_writable_roots(&row.path);
    let common = f.repo.join(".git").canonicalize().unwrap();
    assert_eq!(roots.len(), 4);
    assert_eq!(roots[0], common.join("worktrees").join("t12"));
    assert_eq!(roots[1], common.join("objects"));
    assert_eq!(roots[2], common.join("refs"));
    assert_eq!(roots[3], common.join("logs"));
    // The main checkout keeps its `.git` inside the workspace, so it needs nothing.
    assert!(git_writable_roots(&f.repo).is_empty());
    let flag = writable_roots_override(&roots);
    assert!(
        flag.starts_with("sandbox_workspace_write.writable_roots=[\"/"),
        "{flag}"
    );
}

fn plain_copy(from: &Path, to: &Path) -> autoseed::CowResult {
    let ok = Command::new("cp")
        .arg("-R")
        .arg(from)
        .arg(to)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    autoseed::CowResult::Copied
}

fn no_cow(_: &Path, _: &Path) -> autoseed::CowResult {
    autoseed::CowResult::Unsupported
}

fn broken_cow(_: &Path, _: &Path) -> autoseed::CowResult {
    autoseed::CowResult::Failed("disk on fire".into())
}

fn auto_fixture(copier: autoseed::CowCopier) -> Fixture {
    let mut f = fixture();
    f.manager = f.manager.clone().with_copier(copier);
    std::fs::write(f.repo.join(".gitignore"), "node_modules/\ntarget/\n").unwrap();
    sh(&f.repo, &["add", ".gitignore"]);
    sh(&f.repo, &["commit", "-q", "-m", "ignore"]);
    for dir in ["node_modules/pkg", "target/debug", "dist"] {
        std::fs::create_dir_all(f.repo.join(dir)).unwrap();
        std::fs::write(f.repo.join(dir).join("f"), "1").unwrap();
    }
    f
}

#[test]
fn auto_seed_copies_only_existing_ignored_folders() {
    let f = auto_fixture(plain_copy);
    let row = f
        .manager
        .ensure_worktree("p1", 30, "Auto", &f.repo)
        .unwrap();
    assert!(row.path.join("node_modules/pkg/f").is_file());
    assert!(row.path.join("target/debug/f").is_file());
    // `dist` exists but is not ignored, `web/node_modules` does not exist.
    assert!(!row.path.join("dist").exists());
    assert!(!row.path.join("web/node_modules").exists());
    assert!(
        row.setup_log.contains("seeded node_modules"),
        "{}",
        row.setup_log
    );
}

#[test]
fn an_explicit_empty_list_disables_the_auto_seed() {
    let f = auto_fixture(plain_copy);
    set_setup(&f, "p1", "", 60, &[]);
    let row = f
        .manager
        .ensure_worktree("p1", 31, "None", &f.repo)
        .unwrap();
    assert!(!row.path.join("node_modules").exists());
    let stored = f.manager.store.worktree_project_settings("p1").unwrap();
    assert_eq!(stored.seed_paths, Some(vec![]));
    assert_eq!(ProjectWorktreeSettings::default().seed_paths, None);
}

#[test]
fn nothing_is_copied_when_copy_on_write_is_unavailable() {
    let f = auto_fixture(no_cow);
    let row = f
        .manager
        .ensure_worktree("p1", 32, "NoCow", &f.repo)
        .unwrap();
    assert!(!row.path.join("node_modules").exists());
    assert!(
        row.setup_log.contains("copy-on-write is not available"),
        "{}",
        row.setup_log
    );
    assert_eq!(row.state, State::Ready);
}

#[test]
fn a_seed_failure_does_not_fail_the_run() {
    let f = auto_fixture(broken_cow);
    let row = f
        .manager
        .ensure_worktree("p1", 33, "Broken", &f.repo)
        .unwrap();
    assert_eq!(row.state, State::Ready);
    assert!(
        row.setup_log
            .contains("could not seed node_modules: disk on fire")
    );
}

#[test]
fn a_folder_over_the_size_cap_and_a_symlink_are_skipped() {
    let f = auto_fixture(plain_copy);
    let outside = f.repo.parent().unwrap().join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::remove_dir_all(f.repo.join("target")).unwrap();
    std::os::unix::fs::symlink(&outside, f.repo.join("target")).unwrap();
    let to = f.repo.parent().unwrap().join("wt");
    std::fs::create_dir_all(&to).unwrap();
    let notes = autoseed::auto_seed(
        &f.repo,
        &to,
        plain_copy,
        0,
        crate::foundation::lang::Lang::En,
    );
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("not seeding node_modules")),
        "{notes:?}"
    );
    assert!(!to.join("target").exists());
    assert!(!to.join("node_modules").exists());
}

#[test]
fn the_real_copier_never_leaves_a_partial_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let from = tmp.path().join("missing");
    let to = tmp.path().join("out");
    assert!(matches!(
        autoseed::cow_copy(&from, &to),
        autoseed::CowResult::Failed(_)
    ));
    assert!(!to.exists());
}

/// A worktree whose removal began and stopped half way, with some of its files already gone.
fn half_removed(f: &Fixture, task: i64) -> Worktree {
    let row = f
        .manager
        .ensure_worktree("p1", task, "Half", &f.repo)
        .unwrap();
    std::fs::remove_file(row.path.join("a.txt")).unwrap();
    f.manager
        .store
        .set_worktree_state("p1", task, State::Removing, None)
        .unwrap();
    row
}

fn state_of(f: &Fixture, task: i64) -> State {
    f.manager
        .store
        .worktree_of("p1", task)
        .unwrap()
        .unwrap()
        .state
}

#[test]
fn a_removal_that_stopped_half_way_is_finished_at_start() {
    let f = fixture();
    let row = half_removed(&f, 61);
    // A plain removal is what got stuck: git sees the missing file as a change.
    let git = Git::new(&f.repo);
    git.unlock(&row.path).unwrap();
    assert!(git.remove_worktree(&row.path).is_err());
    let report = f.manager.reconcile().unwrap();
    assert_eq!(report.removals_finished, vec![("p1".to_owned(), 61)]);
    assert_eq!(state_of(&f, 61), State::Removed);
    assert!(!row.path.exists());
    assert!(!git.branch_exists(&row.branch));
}

#[test]
fn the_sweep_finishes_a_stuck_removal_and_a_folder_without_its_git_link() {
    let f = fixture();
    let row = half_removed(&f, 62);
    std::fs::remove_file(row.path.join(".git")).unwrap();
    let report = f.manager.sweep(10, |_, _| CardFate::Done).unwrap();
    assert_eq!(report.removed.len(), 1);
    assert_eq!(state_of(&f, 62), State::Removed);
    assert!(!row.path.exists());
    let listed = Git::new(&f.repo).list().unwrap();
    assert!(listed.iter().all(|w| !same_path(&w.path, &row.path)));
}

#[test]
fn a_half_removed_worktree_with_a_change_is_kept_with_the_reason() {
    let f = fixture();
    let row = half_removed(&f, 63);
    std::fs::write(row.path.join("new.txt"), "work\n").unwrap();
    let report = f.manager.sweep(10, |_, _| CardFate::Done).unwrap();
    assert!(report.removed.is_empty());
    assert_eq!(report.kept.len(), 1);
    let kept = f.manager.store.worktree_of("p1", 63).unwrap().unwrap();
    assert_eq!(kept.state, State::Retained);
    assert!(
        kept.reason.contains("uncommitted changes"),
        "{}",
        kept.reason
    );
    assert_eq!(
        std::fs::read_to_string(row.path.join("new.txt")).unwrap(),
        "work\n"
    );
}

#[test]
fn a_removal_under_way_takes_no_place_and_a_full_limit_says_which_cards_hold_it() {
    let f = fixture();
    f.manager.store.set_worktree_limit(Some(2)).unwrap();
    half_removed(&f, 64);
    // The stuck removal counts for nothing: two more cards get their worktrees.
    f.manager
        .ensure_worktree("p1", 65, "Busy", &f.repo)
        .unwrap();
    f.manager
        .store
        .set_worktree_state("p1", 65, State::InUse, None)
        .unwrap();
    let kept = f
        .manager
        .ensure_worktree("p1", 66, "Kept", &f.repo)
        .unwrap();
    std::fs::write(kept.path.join("dirty.txt"), "x").unwrap();
    // The sweep finishes 64, keeps 66 with its reason, and leaves 65 to its run.
    let fate = |_: &str, task: i64| {
        if task == 66 {
            CardFate::Done
        } else {
            CardFate::Active
        }
    };
    f.manager.sweep(10, fate).unwrap();
    let err = f
        .manager
        .ensure_worktree("p1", 67, "Next", &f.repo)
        .unwrap_err();
    let WorktreeError::Limit(reason) = err else {
        panic!("{err}");
    };
    assert!(reason.contains("2 of 2"), "{reason}");
    assert!(reason.contains("card #65 (a run is using it)"), "{reason}");
    assert!(
        reason.contains("card #66 (kept: it has uncommitted changes)"),
        "{reason}"
    );
    assert!(!reason.contains("#64"), "{reason}");
}

#[test]
fn a_worktree_stops_resolving_once_a_removal_is_finished_at_start() {
    let f = fixture();
    let project = "0123456789abcdef0123456789abcdef";
    let shared = f.repo.parent().unwrap().join("shared");
    let row = f
        .manager
        .ensure_worktree(project, 64, "Half", &f.repo)
        .unwrap();
    let bound = crate::system::worktree::folders::worktree_bindings(&shared);
    assert!(bound.iter().any(|b| b.folder == row.path));
    std::fs::remove_file(row.path.join("a.txt")).unwrap();
    f.manager
        .store
        .set_worktree_state(project, 64, State::Removing, None)
        .unwrap();
    // The server stopped half way through the removal; the restart finishes it.
    let report = f.manager.reconcile().unwrap();
    assert_eq!(report.removals_finished, vec![(project.to_owned(), 64)]);
    let bound = crate::system::worktree::folders::worktree_bindings(&shared);
    assert!(bound.iter().all(|b| b.folder != row.path));
}
