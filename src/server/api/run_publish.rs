//! Whether a card's session is told to publish its work, and the rule block that says how.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::rap::scheduler::Provider;

/// True when the session should push its branch, open a pull request, and wait for CI. It is
/// on by default. It is off when `<data dir>/agent-policy.json` has `"publish": false`, when
/// the workspace has no `origin` remote on github.com, or when `gh` is not on `PATH`. A Codex
/// session can publish only when the policy file also has `"codexPublish": true`, because only
/// then does the board open its network (see `rap::scheduler::codex_network`).
pub(crate) fn publish_enabled(data_dir: &Path, workspace: &Path, provider: Provider) -> bool {
    policy_allows(data_dir)
        && (provider != Provider::Codex || codex_publish_allowed(data_dir))
        && gh_on_path()
        && origin_is_github(workspace)
}

/// `"codexPublish": true` in the policy file; anything else, or no file, leaves it off.
fn codex_publish_allowed(data_dir: &Path) -> bool {
    std::fs::read(data_dir.join("agent-policy.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| {
            value
                .get("codexPublish")
                .and_then(serde_json::Value::as_bool)
        })
        .unwrap_or(false)
}

/// The policy file is optional and read tolerantly: a missing, unreadable, or malformed file,
/// or one without a boolean `publish`, leaves publishing on.
fn policy_allows(data_dir: &Path) -> bool {
    std::fs::read(data_dir.join("agent-policy.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value.get("publish").and_then(serde_json::Value::as_bool))
        .unwrap_or(true)
}

fn gh_on_path() -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path)
            .any(|dir| dir.join("gh").is_file() || dir.join("gh.exe").is_file())
    })
}

fn origin_is_github(workspace: &Path) -> bool {
    let Ok(mut child) = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .current_dir(workspace)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
    let Ok(output) = child.wait_with_output() else {
        return false;
    };
    output.status.success() && is_github_url(String::from_utf8_lossy(&output.stdout).trim())
}

fn is_github_url(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
    rest.to_ascii_lowercase().starts_with("github.com")
}

/// The rule block for a session that publishes its work, added after the working rules.
/// How many failed fix rounds a session tries before it records why and stops.
const MAX_FIX_ROUNDS: u32 = 5;
/// How long a session waits for checks and the merge before it records why and stops.
const MAX_WAIT_HOURS: u32 = 3;

pub(crate) fn publish_rules(task_id: i64, project: &str) -> String {
    format!(
        "\n## Publish your work\n\n\
         Your work is not done at a local commit. Publish it and see it merged.\n\n\
         1. Commit your work on the card's branch (the board made a worktree branch \
         `rap/t{task_id}-<slug>`). Read the repository's AGENTS.md or CONTRIBUTING first and \
         follow its rules for branch names and for pull request titles and bodies. You may \
         push the branch under a better name.\n\
         2. Push the branch. Never push to `main` or `master`, and never force-push.\n\
         3. Open a pull request with `gh pr create` (not a draft, unless the repository's rules \
         say otherwise). Record its URL with `rap --project \"{project}\" history add {task_id} \
         --reason \"<PR URL>\"`.\n\
         4. Wait for CI in the foreground of this turn: run `gh pr checks <number> --watch` \
         as an ordinary command (never in the background, and never end your turn while \
         you are waiting: your session closes when the turn ends and a background watcher \
         dies with it). If the command times out, run it again; or poll `gh pr checks \
         <number>` with `sleep 60` between runs. Keep going until every required check \
         passes. When one fails, read the \
         log with `gh run view <run> --log-failed`, fix the cause, commit, and push. If a job \
         failed for a plainly unrelated or flaky reason, rerun it once with \
         `gh run rerun --failed`. Record each change of CI status in the card history.\n\
         5. When every required check passes, merge with a merge commit: \
         `gh pr merge <number> --merge`. If the pull request cannot be merged yet, use \
         `gh pr merge <number> --auto --merge` so GitHub merges it when the checks pass. Never \
         use `--admin`, and never bypass or skip a failing check.\n\
         6. If the pull request becomes conflicting because other work was merged, merge \
         `origin/main` into your branch, resolve the conflicts, run the repository's own \
         checks, push, and wait for CI again. A pull request that targets another feature \
         branch follows the stacked-pull-request rules in AGENTS.md. Keep watching until the \
         pull request is MERGED, then record the merged pull request URL in the card history \
         and finish.\n\
         7. If a push, a `gh` command or the merge is refused or denied, or you cannot fix a \
         failure after {MAX_FIX_ROUNDS} rounds, or you have waited more than {MAX_WAIT_HOURS} \
         hours, record the reason with `rap --project \"{project}\" history add {task_id} \
         --reason \"<why>\"` and stop. Do not loop.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_policy_file_can_turn_publishing_off_and_is_read_tolerantly() {
        let dir = tempfile::tempdir().unwrap();
        assert!(policy_allows(dir.path()));
        let file = dir.path().join("agent-policy.json");
        std::fs::write(&file, r#"{"publish": false}"#).unwrap();
        assert!(!policy_allows(dir.path()));
        std::fs::write(&file, r#"{"publish": true}"#).unwrap();
        assert!(policy_allows(dir.path()));
        for odd in ["not json", "{}", r#"{"publish": "no"}"#] {
            std::fs::write(&file, odd).unwrap();
            assert!(policy_allows(dir.path()), "{odd}");
        }
    }

    #[test]
    fn a_codex_session_publishes_only_when_the_policy_file_opts_in() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!codex_publish_allowed(dir.path()));
        let file = dir.path().join("agent-policy.json");
        for (text, want) in [
            (r#"{"codexPublish": true}"#, true),
            (r#"{"codexPublish": false}"#, false),
            (r#"{"codexPublish": "yes"}"#, false),
            ("not json", false),
            ("{}", false),
        ] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(codex_publish_allowed(dir.path()), want, "{text}");
        }
    }

    #[test]
    fn only_github_remotes_count() {
        for url in [
            "https://github.com/a/b.git",
            "git@github.com:a/b.git",
            "ssh://git@github.com/a/b",
            "https://user@github.com/a/b",
        ] {
            assert!(is_github_url(url), "{url}");
        }
        for url in ["https://gitlab.com/a/b", "git@example.com:a/b", ""] {
            assert!(!is_github_url(url), "{url}");
        }
    }
}
