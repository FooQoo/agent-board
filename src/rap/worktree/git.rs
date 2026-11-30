//! The `git` command line, run without a terminal and with a time limit. Output is parsed from
//! porcelain forms only. Nothing here touches the database.

use std::path::{Path, PathBuf};

use super::exec::{GitError, parse_list, raw, run_in};
use std::time::Duration;

/// The oldest git whose `worktree` commands this module relies on.
pub const MIN_GIT: (u32, u32) = (2, 38);
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);
const FETCH_TIMEOUT: Duration = Duration::from_secs(20);

/// Why a folder cannot have worktrees, in words for the person; `None` when it can.
pub fn shared_reason(repo: &Path) -> Option<String> {
    match version() {
        Err(e) => return Some(format!("git is not available: {e}")),
        Ok(v) if v < MIN_GIT => {
            return Some(format!(
                "git {}.{} is older than {}.{}",
                v.0, v.1, MIN_GIT.0, MIN_GIT.1
            ));
        }
        Ok(_) => {}
    }
    let git = Git::new(repo);
    if git.run(&["rev-parse", "--git-dir"]).is_err() {
        return Some("the folder is not a git repository".into());
    }
    if git
        .run(&["rev-parse", "--is-bare-repository"])
        .ok()
        .as_deref()
        == Some("true")
    {
        return Some("the repository is bare".into());
    }
    if git
        .run(&["rev-parse", "--verify", "-q", "HEAD^{commit}"])
        .is_err()
    {
        return Some("the repository has no commits".into());
    }
    None
}

/// The installed git as `(major, minor)`.
pub fn version() -> Result<(u32, u32), GitError> {
    let out = run_in(None, &["--version"], DEFAULT_TIMEOUT)?;
    let numbers = out.split_whitespace().nth(2).unwrap_or_default();
    let mut parts = numbers.split('.').map(|p| p.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(major), Some(minor)) => Ok((major, minor)),
        _ => Err(GitError::Failed {
            command: "--version".into(),
            message: format!("unrecognized output {out:?}"),
        }),
    }
}

/// One entry of `git worktree list`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListedWorktree {
    pub path: PathBuf,
    pub head: String,
    /// The checked-out branch name without `refs/heads/`; `None` when detached.
    pub branch: Option<String>,
    pub locked: bool,
    /// Why it is locked, as given to `git worktree lock --reason`; empty for none.
    pub lock_reason: String,
    pub prunable: bool,
}

/// The base a new worktree starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub reference: String,
    pub sha: String,
}

/// Runs git inside one repository.
pub struct Git {
    repo: PathBuf,
}

impl Git {
    pub fn new(repo: &Path) -> Self {
        Self {
            repo: repo.to_path_buf(),
        }
    }

    pub fn run(&self, args: &[&str]) -> Result<String, GitError> {
        run_in(Some(&self.repo), args, DEFAULT_TIMEOUT)
    }

    pub fn toplevel(&self) -> Result<PathBuf, GitError> {
        self.run(&["rev-parse", "--show-toplevel"])
            .map(PathBuf::from)
    }

    /// The tip of the default branch after a best-effort fetch, or of the local default branch.
    pub fn base(&self) -> Result<Base, GitError> {
        if let Ok(remote) = self.run(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
            let branch = remote.strip_prefix("origin/").unwrap_or(&remote).to_owned();
            // Best effort: an offline or unauthenticated remote leaves the last fetched tip.
            let _ = run_in(
                Some(&self.repo),
                &["fetch", "origin", &branch],
                FETCH_TIMEOUT,
            );
            if let Ok(sha) = self.commit_of(&remote) {
                return Ok(Base {
                    reference: remote,
                    sha,
                });
            }
        }
        for name in ["main", "master"] {
            if let Ok(sha) = self.commit_of(&format!("refs/heads/{name}")) {
                return Ok(Base {
                    reference: name.into(),
                    sha,
                });
            }
        }
        if let Ok(name) = self.run(&["symbolic-ref", "--short", "-q", "HEAD"]) {
            let sha = self.commit_of(&format!("refs/heads/{name}"))?;
            return Ok(Base {
                reference: name,
                sha,
            });
        }
        Ok(Base {
            reference: "HEAD".into(),
            sha: self.commit_of("HEAD")?,
        })
    }

    fn commit_of(&self, name: &str) -> Result<String, GitError> {
        self.run(&["rev-parse", "--verify", "-q", &format!("{name}^{{commit}}")])
    }

    pub fn branch_exists(&self, branch: &str) -> bool {
        self.run(&[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ])
        .is_ok()
    }

    /// Creates the worktree on a new branch cut from `sha`.
    pub fn add_new_branch(&self, path: &Path, branch: &str, sha: &str) -> Result<(), GitError> {
        let path = path.to_string_lossy();
        self.run(&["worktree", "add", "-b", branch, &path, sha])
            .map(drop)
    }

    /// Creates the worktree on a branch that already exists.
    pub fn add_existing_branch(&self, path: &Path, branch: &str) -> Result<(), GitError> {
        let path = path.to_string_lossy();
        self.run(&["worktree", "add", &path, branch]).map(drop)
    }

    pub fn lock(&self, path: &Path, reason: &str) -> Result<(), GitError> {
        let path = path.to_string_lossy();
        self.run(&["worktree", "lock", "--reason", reason, &path])
            .map(drop)
    }

    pub fn unlock(&self, path: &Path) -> Result<(), GitError> {
        let path = path.to_string_lossy();
        self.run(&["worktree", "unlock", &path]).map(drop)
    }

    /// Removes a clean worktree. There is no force: git itself refuses a dirty one.
    pub fn remove_worktree(&self, path: &Path) -> Result<(), GitError> {
        let path = path.to_string_lossy();
        self.run(&["worktree", "remove", &path]).map(drop)
    }

    /// Deletes a branch that holds no unpublished commit (checked by the caller).
    pub fn delete_branch(&self, branch: &str) -> Result<(), GitError> {
        self.run(&["branch", "-D", branch]).map(drop)
    }

    pub fn repair(&self) -> Result<(), GitError> {
        self.run(&["worktree", "repair"]).map(drop)
    }

    pub fn prune(&self) -> Result<(), GitError> {
        self.run(&["worktree", "prune"]).map(drop)
    }

    /// Lines of `git status --porcelain` inside a worktree; empty for a clean tree.
    pub fn status(&self, worktree: &Path) -> Result<String, GitError> {
        run_in(Some(worktree), &["status", "--porcelain"], DEFAULT_TIMEOUT)
    }

    /// How many commits of `branch` are on neither `base_sha` nor any remote branch.
    pub fn unpublished_commits(&self, branch: &str, base_sha: &str) -> Result<usize, GitError> {
        let out = self.run(&[
            "rev-list",
            "--count",
            &format!("refs/heads/{branch}"),
            "--not",
            base_sha,
            "--remotes",
        ])?;
        Ok(out.trim().parse().unwrap_or(0))
    }

    /// Brings the base's remote branch up to date, best effort: an offline or unauthenticated
    /// remote leaves the last fetched tip. A local base needs nothing.
    pub fn fetch_base(&self, base_ref: &str) {
        if let Some(branch) = base_ref.strip_prefix("origin/") {
            let _ = run_in(
                Some(&self.repo),
                &["fetch", "origin", branch],
                FETCH_TIMEOUT,
            );
        }
    }

    /// Whether every commit of `branch` is in the base it was cut from: the remote branch
    /// `base_ref` names, or the local branch of the same name. An error when neither exists,
    /// so the caller cannot tell.
    pub fn merged_into_base(&self, branch: &str, base_ref: &str) -> Result<bool, GitError> {
        let name = base_ref.strip_prefix("origin/").unwrap_or(base_ref);
        let bases: Vec<String> = [base_ref.to_owned(), format!("refs/heads/{name}")]
            .into_iter()
            .filter(|base| self.commit_of(base).is_ok())
            .collect();
        if bases.is_empty() {
            return Err(GitError::Spawn(format!(
                "the base {base_ref} was not found"
            )));
        }
        let tip = format!("refs/heads/{branch}");
        let mut args = vec!["rev-list", "--count", tip.as_str(), "--not"];
        args.extend(bases.iter().map(String::as_str));
        Ok(self.run(&args)?.trim() == "0")
    }

    /// The subjects of the first commits of `branch` that are on neither `base_sha` nor a remote.
    pub fn unpublished_subjects(
        &self,
        branch: &str,
        base_sha: &str,
    ) -> Result<Vec<String>, GitError> {
        let out = self.run(&[
            "log",
            "--format=%h %s",
            "-n",
            "20",
            &format!("refs/heads/{branch}"),
            "--not",
            base_sha,
            "--remotes",
        ])?;
        Ok(out.lines().map(str::to_owned).collect())
    }

    /// Removes a worktree together with its uncommitted changes. Only a person's confirmed
    /// discard calls this; the branch and its commits stay.
    pub fn remove_worktree_discarding(&self, path: &Path) -> Result<(), GitError> {
        let path = path.to_string_lossy();
        self.run(&["worktree", "remove", "--force", &path])
            .map(drop)
    }

    pub fn list(&self) -> Result<Vec<ListedWorktree>, GitError> {
        let out = raw(
            Some(&self.repo),
            &["worktree", "list", "--porcelain", "-z"],
            DEFAULT_TIMEOUT,
        )?;
        Ok(parse_list(&out))
    }
}
