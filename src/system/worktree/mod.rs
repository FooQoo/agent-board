//! One git worktree per board card, so cards can run side by side. The manager shells out to
//! `git`, records each worktree in `board_worktrees`, and never runs git inside a database
//! transaction. A folder that cannot have worktrees (not a git repository, no commits, a bare
//! repository, an old git) gets a `shared` row that names the folder itself and says why.

mod autoseed;
mod exec;
pub mod folders;
pub mod git;
mod lifecycle;
mod removal;
pub mod sandbox;
mod scratch;
mod seed_note;
mod settings;
pub mod setup;
mod store;
mod sweep;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;

pub use exec::GitError;
pub use git::ListedWorktree;
use git::{Git, shared_reason};
pub use lifecycle::{Inspection, Reconcile};
pub use settings::ProjectWorktreeSettings;
pub use sweep::{CardFate, RETENTION_SECONDS, Sweep};

use crate::system::store::{RuntimeError, RuntimeStore};

const SLUG_MAX: usize = 40;

#[derive(Debug, thiserror::Error)]
pub enum WorktreeError {
    #[error(transparent)]
    Git(#[from] GitError),
    #[error(transparent)]
    Store(#[from] RuntimeError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The worktree holds work that removing it would lose.
    #[error("the worktree was kept: {0}")]
    Refused(String),
    /// No worktree can be made now; waiting for one to be removed helps.
    #[error("{0}")]
    Limit(String),
    /// The project's setup command did not succeed; the worktree is kept and setup runs again
    /// the next time the card starts.
    #[error("{0}")]
    Setup(String),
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
    /// The exit code of the project's setup command; `None` when it did not run or was killed.
    pub setup_exit: Option<i32>,
    /// The end of the setup command's output, and of the seeding notes before it.
    pub setup_log: String,
}

/// Creates, finds, and removes the worktrees under `<data area>/worktrees`.
#[derive(Clone)]
pub struct WorktreeManager {
    store: RuntimeStore,
    root: PathBuf,
    // Serializes `ensure_worktree`, so two callers do not both create one card's worktree.
    gate: Arc<Mutex<()>>,
    // Held through every removal, so the sweep never finishes one that is still under way.
    // Taken after `gate` when both are held.
    removal: Arc<Mutex<()>>,
    // Clones a dependency folder into a new worktree; replaced in tests.
    copier: autoseed::CowCopier,
}

impl WorktreeManager {
    /// A manager whose worktrees live under `<data_dir>/worktrees`.
    pub fn new(store: RuntimeStore, data_dir: &Path) -> Result<Self, WorktreeError> {
        let root = data_dir.join("worktrees");
        std::fs::create_dir_all(&root)?;
        Ok(Self {
            store,
            root: root.canonicalize()?,
            gate: Arc::default(),
            removal: Arc::default(),
            copier: autoseed::cow_copy,
        })
    }

    #[cfg(test)]
    fn with_copier(mut self, copier: autoseed::CowCopier) -> Self {
        self.copier = copier;
        self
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
        self.root.join(project).join(run_tag(task_id))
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
                scratch::prepare(&row.path)?;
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
                    self.make_room(project_id, task_id)?;
                    self.store.put_worktree(&row)?;
                    row
                }
            },
        };
        if let Err(e) = self.create(&row).map_err(WorktreeError::from) {
            let _ = self
                .store
                .set_worktree_state(project_id, task_id, State::Failed, None);
            return Err(e);
        }
        if let Err(e) = scratch::prepare(&row.path).and_then(|()| self.prepare(&row)) {
            let _ = self
                .store
                .set_worktree_state(project_id, task_id, State::Failed, None);
            return Err(e);
        }
        self.store
            .set_worktree_state(project_id, task_id, State::Ready, None)?;
        Ok(self.store.worktree_of(project_id, task_id)?.unwrap_or(row))
    }

    /// Fails with [`WorktreeError::Limit`] when a person set a limit and no more worktrees may
    /// be made. Retained worktrees that are safe to remove give way first, oldest first. With no
    /// limit set, the default, a card never waits for a worktree.
    fn make_room(&self, project_id: &str, task_id: i64) -> Result<(), WorktreeError> {
        let Some(limit) = self.store.worktree_limit()? else {
            return Ok(());
        };
        loop {
            let existing = self.store.worktrees_in_use_except(project_id, task_id)?;
            if existing < limit {
                return Ok(());
            }
            let reclaimed = self
                .store
                .worktrees()?
                .into_iter()
                .filter(|w| w.mode == Mode::Worktree && w.state == State::Retained)
                .any(|w| self.remove(&w.project_id, w.task_id).is_ok());
            if !reclaimed {
                return Err(WorktreeError::Limit(
                    self.limit_reason(project_id, task_id, limit)?,
                ));
            }
        }
    }

    /// Seeds ignored folders and runs the project's setup command in a new worktree. Its output
    /// stays on the row; a command that fails or times out fails the worktree.
    fn prepare(&self, row: &Worktree) -> Result<(), WorktreeError> {
        let settings = self.store.worktree_project_settings(&row.project_id)?;
        // The board's language, read from the data area that holds the worktrees folder.
        let lang = self
            .root
            .parent()
            .map(crate::foundation::lang::saved_lang_in)
            .unwrap_or_default();
        // Folders the project named override the automatic list; an empty list means none.
        let notes = match &settings.seed_paths {
            Some(paths) => setup::seed(&row.repo_root, &row.path, paths, lang),
            None => autoseed::auto_seed(
                &row.repo_root,
                &row.path,
                self.copier,
                autoseed::AUTO_SEED_MAX_BYTES,
                lang,
            ),
        };
        let mut log = notes.join("\n");
        let mut result = Ok(());
        let mut exit = None;
        if !settings.setup_command.trim().is_empty() {
            let timeout = std::time::Duration::from_secs(settings.setup_timeout_seconds as u64);
            let outcome = setup::run_setup(&row.path, &settings.setup_command, timeout, lang);
            exit = outcome.exit;
            if !log.is_empty() {
                log.push('\n');
            }
            log.push_str(&outcome.output);
            if !outcome.succeeded() {
                let tail: String = outcome
                    .output
                    .trim()
                    .chars()
                    .rev()
                    .take(400)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                result = Err(WorktreeError::Setup(format!(
                    "The setup command failed in the card's worktree ({}): {tail}",
                    outcome
                        .exit
                        .map_or_else(|| "stopped".to_owned(), |c| format!("exit {c}"))
                )));
            }
        }
        self.store
            .record_worktree_setup(&row.project_id, row.task_id, exit, &log)?;
        result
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
            setup_exit: None,
            setup_log: String::new(),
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
            git.lock(&row.path, &format!("agboard {}", run_tag(row.task_id)))?;
        }
        Ok(())
    }

    /// Removes a card's worktree and its branch. It refuses, and changes nothing, when the
    /// worktree has uncommitted changes or the branch has commits that are neither on the base
    /// nor on a remote. It forces only to finish a removal that stopped half way, and only
    /// over files that were deleted (see `removal`).
    pub fn remove(&self, project_id: &str, task_id: i64) -> Result<(), WorktreeError> {
        let _removal = self.removal.lock().unwrap_or_else(|e| e.into_inner());
        let Some(row) = self.store.worktree_of(project_id, task_id)? else {
            return Err(RuntimeError::NotFound("worktree").into());
        };
        if row.mode == Mode::Shared || row.state == State::Removed {
            self.store
                .set_worktree_state(project_id, task_id, State::Removed, None)?;
            return Ok(());
        }
        // A removal that stopped half way was checked when it began; finish it.
        if row.state == State::Removing {
            return self.finish_removal(&row);
        }
        let git = Git::new(&row.repo_root);
        if let Some(why) = self.foreign_lock(&row)? {
            return Err(WorktreeError::Refused(why));
        }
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
            // Commits that are in the base (main) since are saved, whether pushed or not.
            if ahead > 0
                && !git
                    .merged_into_base(&row.branch, &row.base_ref)
                    .unwrap_or(false)
            {
                return Err(WorktreeError::Refused(format!(
                    "its branch has {ahead} commit(s) that are not on the base or a remote"
                )));
            }
        }
        self.store
            .set_worktree_state(project_id, task_id, State::Removing, None)?;
        self.finish_removal(&row)
    }

    /// Why a card's worktree is locked by someone other than the board, if it is. The board
    /// unlocks only its own lock (`agboard t<task-id>`) before a removal; a lock a person set stays.
    pub(super) fn foreign_lock(&self, row: &Worktree) -> Result<Option<String>, WorktreeError> {
        if row.mode != Mode::Worktree || !row.path.is_dir() {
            return Ok(None);
        }
        let listed = Git::new(&row.repo_root).list()?;
        Ok(listed
            .into_iter()
            .find(|w| same_path(&w.path, &row.path))
            .filter(|w| w.locked && !w.lock_reason.starts_with("agboard t"))
            .map(|w| {
                let reason = w.lock_reason.trim();
                if reason.is_empty() {
                    "it is locked by someone other than the board".to_owned()
                } else {
                    format!("it is locked by someone other than the board ({reason})")
                }
            }))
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

/// What names a run's worktree and branch: `t<task-id>` for a card, `e<n>` for the epic whose run
/// key is `-n`.
fn run_tag(task_id: i64) -> String {
    if task_id < 0 {
        format!("e{}", task_id.unsigned_abs())
    } else {
        format!("t{task_id}")
    }
}

/// `agboard/t<task-id>-<slug>` (`agboard/e<n>-<slug>` for an epic's run): the slug is the title in
/// lower-case ASCII, at most 40 characters.
pub fn branch_name(task_id: i64, title: &str) -> String {
    let slug = slugify(title);
    let tag = run_tag(task_id);
    if slug.is_empty() {
        format!("agboard/{tag}")
    } else {
        format!("agboard/{tag}-{slug}")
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
