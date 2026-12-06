//! What git and the pull request say about the epic's branch: its commits, whether it is pushed,
//! how far the base has moved on, and its pull request. Each fact is read on its own; one that
//! cannot be read is reported as unknown and never guessed.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::progress::Fact;
use crate::system::store::RuntimeStore;
use crate::system::worktree::Mode;
use crate::system::worktree::git::Git;

/// The most commits listed.
const COMMIT_LIMIT: usize = 30;
/// How long the pull request lookup may take before it counts as unreadable.
const PR_WAIT: Duration = Duration::from_secs(5);

/// Whether the branch is on the remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pushed {
    /// The remote has no branch of this name (as far as the last fetch knows).
    Not,
    /// The remote has it; this many commits of the local branch are not on it yet.
    Ahead(usize),
    /// The remote has every commit.
    Complete,
}

/// The pull request of the branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pr {
    pub number: i64,
    pub url: String,
    /// `OPEN`, `MERGED`, or `CLOSED`, as `gh` says it.
    pub state: String,
}

/// The state of the epic's branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Branch {
    pub name: String,
    /// What the branch was cut from.
    pub base: String,
    /// One line for each commit since the base, newest first.
    pub commits: Fact<Vec<String>>,
    /// How many files have changes that are not committed.
    pub uncommitted: Fact<usize>,
    pub pushed: Fact<Pushed>,
    /// How many commits the base has that the branch does not.
    pub behind_base: Fact<usize>,
    pub pr: Fact<Option<Pr>>,
}

fn unknown<T>(reason: &str) -> Fact<T> {
    Fact::Unknown(reason.to_owned())
}

/// The branch of the epic's run, or why it cannot be read: the run has no worktree yet, or it is
/// not there any more.
pub(crate) fn read(store: &RuntimeStore, project: &str, key: i64) -> Fact<Branch> {
    let row = match store.worktree_of(project, key) {
        Ok(Some(row)) => row,
        Ok(None) => return unknown("the epic has no worktree yet"),
        Err(_) => return unknown("the worktree could not be looked up"),
    };
    if row.mode != Mode::Worktree {
        return unknown(
            "the epic works in the project's own folder, which has no branch of its own",
        );
    }
    if !row.path.is_dir() {
        return unknown("the worktree is not there any more");
    }
    let git = Git::new(&row.path);
    let name = row.branch.clone();
    let commits = if row.base_sha.is_empty() {
        unknown("the base of the branch is not recorded")
    } else {
        let range = format!("{}..HEAD", row.base_sha);
        let limit = COMMIT_LIMIT.to_string();
        match git.run(&["log", "--format=%h %s", "-n", &limit, &range]) {
            Ok(log) => Fact::Known(log.lines().map(str::to_owned).collect()),
            Err(_) => unknown("git could not list the commits"),
        }
    };
    let uncommitted = match git.run(&["status", "--porcelain"]) {
        Ok(status) => Fact::Known(status.lines().filter(|line| !line.is_empty()).count()),
        Err(_) => unknown("git could not read the changes"),
    };
    let behind_base = if row.base_ref.is_empty() {
        unknown("the base of the branch is not recorded")
    } else {
        let range = format!("HEAD..{}", row.base_ref);
        match git
            .run(&["rev-list", "--count", &range])
            .ok()
            .and_then(|count| count.trim().parse().ok())
        {
            Some(count) => Fact::Known(count),
            None => unknown("git could not compare the branch with its base"),
        }
    };
    Fact::Known(Branch {
        pushed: pushed(&git, &name),
        pr: pull_request(&row.path, &name),
        name,
        base: row.base_ref,
        commits,
        uncommitted,
        behind_base,
    })
}

/// Whether the branch is on the remote, from the remote branch the last fetch or push left.
fn pushed(git: &Git, name: &str) -> Fact<Pushed> {
    let remote_ref = format!("refs/remotes/origin/{name}");
    if git
        .run(&["rev-parse", "--verify", "-q", &remote_ref])
        .is_ok()
    {
        let range = format!("{remote_ref}..HEAD");
        return match git
            .run(&["rev-list", "--count", &range])
            .ok()
            .and_then(|count| count.trim().parse::<usize>().ok())
        {
            Some(0) => Fact::Known(Pushed::Complete),
            Some(count) => Fact::Known(Pushed::Ahead(count)),
            None => unknown("git could not compare the branch with the remote"),
        };
    }
    match git.run(&["remote"]) {
        Ok(remotes) if remotes.lines().any(|remote| remote.trim() == "origin") => {
            Fact::Known(Pushed::Not)
        }
        Ok(_) => unknown("the repository has no remote called origin"),
        Err(_) => unknown("git could not list the remotes"),
    }
}

/// The newest pull request of the branch, asked of `gh` with a short limit on the wait.
fn pull_request(folder: &std::path::Path, branch: &str) -> Fact<Option<Pr>> {
    let started = Command::new("gh")
        .args([
            "pr",
            "list",
            "--head",
            branch,
            "--state",
            "all",
            "--limit",
            "1",
            "--json",
            "number,url,state",
        ])
        .current_dir(folder)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = started else {
        return unknown("the GitHub CLI is not available");
    };
    let deadline = Instant::now() + PR_WAIT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return unknown("the GitHub CLI did not answer in time");
            }
        }
    };
    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut out);
    }
    if !status.success() {
        return unknown("the GitHub CLI could not look the branch up");
    }
    parse_pr(&out)
}

/// The pull request in the JSON `gh pr list --json number,url,state` printed.
fn parse_pr(json: &str) -> Fact<Option<Pr>> {
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(json) else {
        return unknown("the GitHub CLI's answer could not be read");
    };
    let Some(first) = list.first() else {
        return Fact::Known(None);
    };
    match (
        first["number"].as_i64(),
        first["url"].as_str(),
        first["state"].as_str(),
    ) {
        (Some(number), Some(url), Some(state)) => Fact::Known(Some(Pr {
            number,
            url: url.to_owned(),
            state: state.to_owned(),
        })),
        _ => unknown("the GitHub CLI's answer could not be read"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pull_request_is_read_from_the_cli_answer_and_a_bad_answer_is_unknown() {
        assert_eq!(parse_pr("[]"), Fact::Known(None));
        let pr = parse_pr(r#"[{"number":7,"url":"https://example.test/pr/7","state":"MERGED"}]"#);
        assert_eq!(
            pr,
            Fact::Known(Some(Pr {
                number: 7,
                url: "https://example.test/pr/7".into(),
                state: "MERGED".into(),
            }))
        );
        assert!(matches!(parse_pr("not json"), Fact::Unknown(_)));
        assert!(matches!(parse_pr(r#"[{"number":7}]"#), Fact::Unknown(_)));
    }

    #[test]
    fn a_run_without_a_worktree_has_no_branch_to_read() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuntimeStore::open(&dir.path().join(crate::brand::DB_FILE)).unwrap();
        let Fact::Unknown(reason) = read(&store, "p", -1) else {
            panic!("there is no worktree");
        };
        assert!(reason.contains("no worktree"), "{reason}");
    }
}
