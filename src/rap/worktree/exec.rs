//! Runs one git process with a time limit and parses its porcelain output.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::git::ListedWorktree;

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("git could not be started: {0}")]
    Spawn(String),
    #[error("git {command} timed out")]
    Timeout { command: String },
    #[error("git {command} failed: {message}")]
    Failed { command: String, message: String },
}

/// Parses `git worktree list --porcelain -z`: fields end with NUL, a record with an empty field.
pub(super) fn parse_list(out: &str) -> Vec<ListedWorktree> {
    let mut entries = Vec::new();
    let mut current: Option<ListedWorktree> = None;
    for field in out.split('\0') {
        if field.is_empty() {
            entries.extend(current.take());
        } else if let Some(path) = field.strip_prefix("worktree ") {
            entries.extend(current.take());
            current = Some(ListedWorktree {
                path: PathBuf::from(path),
                ..Default::default()
            });
        } else if let Some(entry) = current.as_mut() {
            if let Some(head) = field.strip_prefix("HEAD ") {
                entry.head = head.to_owned();
            } else if let Some(branch) = field.strip_prefix("branch ") {
                entry.branch = Some(
                    branch
                        .strip_prefix("refs/heads/")
                        .unwrap_or(branch)
                        .to_owned(),
                );
            } else if field == "locked" {
                entry.locked = true;
            } else if let Some(reason) = field.strip_prefix("locked ") {
                entry.locked = true;
                entry.lock_reason = reason.to_owned();
            } else if field == "prunable" || field.starts_with("prunable ") {
                entry.prunable = true;
            }
        }
    }
    entries.extend(current);
    entries
}

pub(super) fn run_in(
    dir: Option<&Path>,
    args: &[&str],
    timeout: Duration,
) -> Result<String, GitError> {
    raw(dir, args, timeout).map(|out| out.trim().to_owned())
}

pub(super) fn raw(
    dir: Option<&Path>,
    args: &[&str],
    timeout: Duration,
) -> Result<String, GitError> {
    let command = args.first().copied().unwrap_or_default().to_owned();
    let mut cmd = Command::new("git");
    if let Some(dir) = dir {
        cmd.arg("-C").arg(dir);
    }
    cmd.args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| GitError::Spawn(e.to_string()))?;
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(GitError::Timeout { command });
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(GitError::Spawn(e.to_string())),
        }
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    if status.success() {
        Ok(out)
    } else {
        Err(GitError::Failed {
            command,
            message: err.trim().to_owned(),
        })
    }
}
