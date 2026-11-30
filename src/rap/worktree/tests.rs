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
    let store = RapStore::open(&base.join("rap.db")).unwrap();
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
        "rap/t7-add-a-worktree-manager"
    );
    assert_eq!(branch_name(7, "日本語のタイトル"), "rap/t7");
    assert_eq!(branch_name(7, "  --Fix: a/b--  "), "rap/t7-fix-a-b");
    let long = branch_name(1, &"word ".repeat(30));
    let slug = long.strip_prefix("rap/t1-").unwrap();
    assert!(slug.len() <= 40 && !slug.ends_with('-'), "{slug}");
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
    assert_eq!(first.branch, "rap/t3-add-login");
    assert_eq!(first.path, f.manager.root().join("p1").join("t3"));
    assert!(first.path.join("a.txt").is_file());
    assert_eq!(first.base_sha, sh(&f.repo, &["rev-parse", "HEAD"]));
    let listed = f.manager.list(&f.repo).unwrap();
    let mine = listed
        .iter()
        .find(|w| w.path == first.path)
        .expect("listed");
    assert!(mine.locked);
    assert_eq!(mine.branch.as_deref(), Some("rap/t3-add-login"));
    let second = f
        .manager
        .ensure_worktree("p1", 3, "Add login", &f.repo)
        .unwrap();
    assert_eq!(second, first);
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
