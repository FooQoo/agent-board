//! The few read-only git calls `spec scope` makes, each with a time limit.
//!
//! Only metadata is asked for: the repository root, a commit id, the file list of a tree
//! (`ls-tree`, which lists names, modes, and sizes without fetching content), and the number
//! of uncommitted changes. Repository configuration can name programs to run (a file-system
//! monitor, for one), so `status` switches the one that `git status` would start off.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::error::CliError;

const QUICK: Duration = Duration::from_secs(30);
const LISTING: Duration = Duration::from_secs(120);

pub(super) enum GitFailure {
    /// Git ran and refused: the message it printed.
    Refused(String),
    /// Git could not start, or did not finish in time.
    Broken(String),
}

impl From<GitFailure> for CliError {
    fn from(failure: GitFailure) -> CliError {
        match failure {
            GitFailure::Refused(reason) | GitFailure::Broken(reason) => {
                CliError::SpecGitFailed { reason }
            }
        }
    }
}

fn run(dir: &Path, args: &[&str], timeout: Duration) -> Result<Vec<u8>, GitFailure> {
    let command = args.first().copied().unwrap_or_default();
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        // A partial clone must not fetch missing blobs to learn their sizes.
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| GitFailure::Broken(format!("git could not be started: {e}")))?;
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(GitFailure::Broken(format!(
                    "git {command} did not finish within {} seconds.",
                    timeout.as_secs()
                )));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(GitFailure::Broken(e.to_string())),
        }
    };
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    if status.success() {
        Ok(out)
    } else {
        Err(GitFailure::Refused(
            String::from_utf8_lossy(&err).trim().to_owned(),
        ))
    }
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

/// The top-level folder of the repository `dir` is in.
pub(super) fn toplevel(dir: &Path) -> Result<String, GitFailure> {
    run(dir, &["rev-parse", "--show-toplevel"], QUICK).map(text)
}

/// The full id of the commit `rev` names, or `None` when it names no commit.
pub(super) fn resolve_commit(root: &Path, rev: &str) -> Result<Option<String>, GitFailure> {
    if rev.is_empty() || rev.starts_with('-') {
        return Ok(None);
    }
    let spec = format!("{rev}^{{commit}}");
    match run(root, &["rev-parse", "--verify", "--quiet", &spec], QUICK) {
        Ok(out) => Ok(Some(text(out)).filter(|sha| !sha.is_empty())),
        Err(GitFailure::Refused(_)) => Ok(None),
        Err(broken) => Err(broken),
    }
}

/// The content of the file `path` at the commit `sha`, from `git cat-file blob`.
pub(super) fn blob(root: &Path, sha: &str, path: &str) -> Result<Vec<u8>, GitFailure> {
    let object = format!("{sha}:{path}");
    run(root, &["cat-file", "blob", &object], QUICK)
}

/// The number of paths `git status` reports as changed or untracked.
pub(super) fn uncommitted_count(root: &Path) -> Result<usize, GitFailure> {
    let out = run(root, &["status", "--porcelain"], LISTING)?;
    Ok(out.split(|b| *b == b'\n').filter(|l| !l.is_empty()).count())
}

/// One entry of `git ls-tree -r -l`.
pub(super) struct TreeEntry {
    pub mode: String,
    pub kind: String,
    pub size: u64,
    pub path: String,
}

/// Every tracked file of the commit, from `git ls-tree -r -l -z --full-tree`.
pub(super) fn list_tree(root: &Path, sha: &str) -> Result<Vec<TreeEntry>, GitFailure> {
    let out = run(
        root,
        &["ls-tree", "-r", "-l", "-z", "--full-tree", sha],
        LISTING,
    )?;
    let mut entries = Vec::new();
    for record in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let record = String::from_utf8_lossy(record);
        let Some((meta, path)) = record.split_once('\t') else {
            continue;
        };
        let mut fields = meta.split_whitespace();
        let (Some(mode), Some(kind), Some(_object), Some(size)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        entries.push(TreeEntry {
            mode: mode.to_owned(),
            kind: kind.to_owned(),
            size: size.parse().unwrap_or(0),
            path: path.to_owned(),
        });
    }
    Ok(entries)
}
