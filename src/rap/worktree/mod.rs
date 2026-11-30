//! One git worktree per board card, so cards can run side by side. The manager shells out to
//! `git`, records each worktree in `board_worktrees`, and never runs git inside a database
//! transaction. A folder that cannot have worktrees (not a git repository, no commits, a bare
//! repository, an old git) gets a `shared` row that names the folder itself and says why.

mod exec;
pub mod git;
pub mod sandbox;
mod store;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;

pub use exec::GitError;
pub use git::ListedWorktree;
use git::{Git, shared_reason};

use super::{RapError, RapStore};

const SLUG_MAX: usize = 40;

#[derive(Debug, thiserror::Error)]
pub enum WorktreeError {
    #[error(transparent)]
    Git(#[from] GitError),
    #[error(transparent)]
    Store(#[from] RapError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The worktree holds work that removing it would lose.
    #[error("the worktree was kept: {0}")]
    Refused(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Worktree,
    Shared,
}

impl Mode {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Worktree => "worktree",
            Self::Shared => "shared",
        }
    }
    pub(super) fn parse(text: &str) -> Self {
        if text == "shared" {
            Self::Shared
        } else {
            Self::Worktree
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Creating,
    Ready,
    InUse,
    Retained,
    Removing,
    Removed,
    Failed,
}

impl State {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Creating => "creating",
            Self::Ready => "ready",
            Self::InUse => "in_use",
            Self::Retained => "retained",
            Self::Removing => "removing",
            Self::Removed => "removed",
            Self::Failed => "failed",
        }
    }
    pub(super) fn parse(text: &str) -> Self {
        match text {
            "creating" => Self::Creating,
            "in_use" => Self::InUse,
            "retained" => Self::Retained,
            "removing" => Self::Removing,
            "removed" => Self::Removed,
            "failed" => Self::Failed,
            _ => Self::Ready,
        }
    }
}

/// The workspace of one card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub project_id: String,
    pub task_id: i64,
    /// The worktree folder, or the repository folder itself in `shared` mode.
    pub path: PathBuf,
    pub branch: String,
    pub base_ref: String,
    pub base_sha: String,
    pub repo_root: PathBuf,
    pub mode: Mode,
    pub state: State,
    /// Why the card shares the repository folder; empty for a worktree.
    pub reason: String,
    pub created_at: i64,
    pub retained_until: Option<i64>,
}

/// Creates, finds, and removes the worktrees under `<data area>/worktrees`.
#[derive(Clone)]
pub struct WorktreeManager {
    store: RapStore,
    root: PathBuf,
    // Serializes `ensure_worktree`, so two callers do not both create one card's worktree.
    gate: Arc<Mutex<()>>,
}

impl WorktreeManager {
    /// A manager whose worktrees live under `<data_dir>/worktrees`.
    pub fn new(store: RapStore, data_dir: &Path) -> Result<Self, WorktreeError> {
        let root = data_dir.join("worktrees");
        std::fs::create_dir_all(&root)?;
        Ok(Self {
            store,
            root: root.canonicalize()?,
            gate: Arc::default(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path a card's worktree has: `<root>/<project-id>/t<task-id>`.
    pub fn path_for(&self, project_id: &str, task_id: i64) -> PathBuf {
        let project: String = project_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.root.join(project).join(format!("t{task_id}"))
    }

    /// Gives a card its workspace, creating the worktree on the first call and returning the same
    /// row afterwards. A folder that cannot have worktrees yields a `shared` row, not an error.
    pub fn ensure_worktree(
        &self,
        project_id: &str,
        task_id: i64,
        title: &str,
        repo_root: &Path,
    ) -> Result<Worktree, WorktreeError> {
        let _gate = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        let existing = self.store.worktree_of(project_id, task_id)?;
        let row = match existing {
            Some(row) if row.mode == Mode::Shared && row.state == State::Ready => return Ok(row),
            Some(row)
                if matches!(row.state, State::Ready | State::InUse | State::Retained)
                    && row.path.is_dir() =>
            {
                return Ok(row);
            }
            // A creation that was interrupted: finish it with the branch and base it chose.
            Some(row) if row.state == State::Creating && row.mode == Mode::Worktree => row,
            _ => match self.plan(project_id, task_id, title, repo_root)? {
                Plan::Shared(row) => {
                    self.store.put_worktree(&row)?;
                    return Ok(self.store.worktree_of(project_id, task_id)?.unwrap_or(row));
                }
                Plan::Create(row) => {
                    self.store.put_worktree(&row)?;
                    row
                }
            },
        };
        match self.create(&row) {
            Ok(()) => {
                self.store
                    .set_worktree_state(project_id, task_id, State::Ready, None)?;
            }
            Err(e) => {
                let _ = self
                    .store
                    .set_worktree_state(project_id, task_id, State::Failed, None);
                return Err(e.into());
            }
        }
        Ok(self.store.worktree_of(project_id, task_id)?.unwrap_or(row))
    }

    fn plan(
        &self,
        project_id: &str,
        task_id: i64,
        title: &str,
        repo_root: &Path,
    ) -> Result<Plan, WorktreeError> {
        let mut row = Worktree {
            project_id: project_id.to_owned(),
            task_id,
            path: repo_root.to_path_buf(),
            branch: String::new(),
            base_ref: String::new(),
            base_sha: String::new(),
            repo_root: repo_root.to_path_buf(),
            mode: Mode::Shared,
            state: State::Ready,
            reason: String::new(),
            created_at: 0,
            retained_until: None,
        };
        if let Some(reason) = shared_reason(repo_root) {
            row.reason = reason;
            return Ok(Plan::Shared(row));
        }
        let git = Git::new(repo_root);
        let base = git.base()?;
        row.repo_root = git.toplevel()?;
        row.path = self.path_for(project_id, task_id);
        row.branch = branch_name(task_id, title);
        row.base_ref = base.reference;
        row.base_sha = base.sha;
        row.mode = Mode::Worktree;
        row.state = State::Creating;
        Ok(Plan::Create(row))
    }

    fn create(&self, row: &Worktree) -> Result<(), GitError> {
        let git = Git::new(&row.repo_root);
        if let Some(parent) = row.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| GitError::Spawn(e.to_string()))?;
        }
        // A folder that was deleted by hand leaves a stale registration that blocks the add.
        // A locked registration is never pruned, so unlock ours first when its folder is gone.
        if !row.path.exists() {
            let _ = git.unlock(&row.path);
        }
        git.prune()?;
        let listed = git.list()?;
        let registered = listed.iter().find(|w| same_path(&w.path, &row.path));
        if registered.is_none() {
            if git.branch_exists(&row.branch) {
                git.add_existing_branch(&row.path, &row.branch)?;
            } else {
                git.add_new_branch(&row.path, &row.branch, &row.base_sha)?;
            }
        }
        if !registered.is_some_and(|w| w.locked) {
            git.lock(&row.path, &format!("rap t{}", row.task_id))?;
        }
        Ok(())
    }

    /// Removes a card's worktree and its branch. It refuses, and changes nothing, when the
    /// worktree has uncommitted changes or the branch has commits that are neither on the base
    /// nor on a remote. It never forces.
    pub fn remove(&self, project_id: &str, task_id: i64) -> Result<(), WorktreeError> {
        let Some(row) = self.store.worktree_of(project_id, task_id)? else {
            return Err(RapError::NotFound("worktree").into());
        };
        if row.mode == Mode::Shared || row.state == State::Removed {
            self.store
                .set_worktree_state(project_id, task_id, State::Removed, None)?;
            return Ok(());
        }
        let git = Git::new(&row.repo_root);
        if row.path.is_dir() {
            let status = git.status(&row.path)?;
            if !status.is_empty() {
                return Err(WorktreeError::Refused(
                    "it has uncommitted changes".to_owned(),
                ));
            }
        }
        let branch_exists = git.branch_exists(&row.branch);
        if branch_exists {
            let ahead = git.unpublished_commits(&row.branch, &row.base_sha)?;
            if ahead > 0 {
                return Err(WorktreeError::Refused(format!(
                    "its branch has {ahead} commit(s) that are not on the base or a remote"
                )));
            }
        }
        self.store
            .set_worktree_state(project_id, task_id, State::Removing, None)?;
        if row.path.is_dir() {
            let _ = git.unlock(&row.path);
            git.remove_worktree(&row.path)?;
        }
        git.prune()?;
        if branch_exists {
            git.delete_branch(&row.branch)?;
        }
        self.store
            .set_worktree_state(project_id, task_id, State::Removed, None)?;
        Ok(())
    }

    /// What `git worktree list` reports for a repository.
    pub fn list(&self, repo_root: &Path) -> Result<Vec<ListedWorktree>, WorktreeError> {
        Ok(Git::new(repo_root).list()?)
    }

    /// Repairs the links of worktrees whose folder or repository was moved.
    pub fn repair(&self, repo_root: &Path) -> Result<(), WorktreeError> {
        Ok(Git::new(repo_root).repair()?)
    }

    /// Forgets worktrees whose folder is gone.
    pub fn prune(&self, repo_root: &Path) -> Result<(), WorktreeError> {
        Ok(Git::new(repo_root).prune()?)
    }

    /// Folders under the worktrees root that no row names. They are reported and never deleted.
    pub fn orphans(&self) -> Result<Vec<PathBuf>, WorktreeError> {
        let known: HashSet<PathBuf> = self
            .store
            .worktrees()?
            .into_iter()
            .map(|row| row.path)
            .collect();
        let mut found = Vec::new();
        for project in std::fs::read_dir(&self.root)?.flatten() {
            if !project.path().is_dir() {
                continue;
            }
            for entry in std::fs::read_dir(project.path())?.flatten() {
                let path = entry.path();
                if path.is_dir() && !known.contains(&path) {
                    found.push(path);
                }
            }
        }
        found.sort();
        Ok(found)
    }
}

enum Plan {
    Shared(Worktree),
    Create(Worktree),
}

fn same_path(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// `rap/t<task-id>-<slug>`: the slug is the title in lower-case ASCII, at most 40 characters.
pub fn branch_name(task_id: i64, title: &str) -> String {
    let slug = slugify(title);
    if slug.is_empty() {
        format!("rap/t{task_id}")
    } else {
        format!("rap/t{task_id}-{slug}")
    }
}

fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(SLUG_MAX);
    slug.trim_end_matches('-').to_owned()
}
