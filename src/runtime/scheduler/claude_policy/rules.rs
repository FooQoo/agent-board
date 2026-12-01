//! The fixed lists of the Claude Code execution policy: what is denied, what the fallback
//! allow-list holds, which hosts and folders the sandbox opens, and how a rule is matched.

/// The commands a Claude Code execution session may run without approval when the sandbox is
/// not available. A non-interactive session cannot ask anyone, so anything outside this list
/// and the `acceptEdits` file edits is denied. It lets the session report progress with `agboard`,
/// run the project's verification tools, and commit locally.
pub const CLAUDE_EXECUTION_ALLOWED_TOOLS: &[&str] = &[
    "Bash(agboard:*)",
    "Bash(cargo:*)",
    "Bash(pnpm:*)",
    "Bash(just:*)",
    "Bash(git status:*)",
    "Bash(git diff:*)",
    "Bash(git log:*)",
    "Bash(git show:*)",
    "Bash(git add:*)",
    "Bash(git commit:*)",
];

/// Additional explicit approvals that require the OS sandbox.
pub const SANDBOX_SCRIPT_RUNNERS: &[&str] = &["Bash(python3:*)", "Bash(perl:*)"];

/// What the allow-list gains when the session may publish its work: fetch what the branch
/// builds on, push the card's branch, and open, watch and merge its pull request.
pub const PUBLISH_ALLOWED_TOOLS: &[&str] = &[
    "Bash(git fetch:*)",
    "Bash(git pull:*)",
    "Bash(git rebase:*)",
    "Bash(git merge:*)",
    "Bash(git push:*)",
    "Bash(gh pr create:*)",
    "Bash(gh pr view:*)",
    "Bash(gh pr list:*)",
    "Bash(gh pr checks:*)",
    "Bash(gh pr status:*)",
    "Bash(gh pr comment:*)",
    "Bash(gh pr ready:*)",
    "Bash(gh pr edit:*)",
    "Bash(gh pr merge:*)",
    "Bash(gh run list:*)",
    "Bash(gh run view:*)",
    "Bash(gh run watch:*)",
    "Bash(gh run rerun:*)",
    "Bash(gh repo view:*)",
];

/// Denied whatever the policy file says: a guard rail for obviously dangerous operations. The
/// sandbox, not this list, is what contains a session; a wrapper such as `bash -c` slips past
/// these patterns.
pub const DENY_ALWAYS: &[&str] = &[
    "Bash(sudo:*)",
    "Bash(rm -rf /)",
    "Bash(rm -rf ~)",
    "Bash(rm -rf ~/)",
    "Bash(rm -rf $HOME)",
    "Bash(rm -rf .)",
    "Bash(rm -rf ..)",
    "Bash(curl *| sh*)",
    "Bash(curl *| bash*)",
    "Bash(curl *| zsh*)",
    "Bash(wget *| sh*)",
    "Bash(wget *| bash*)",
    "Bash(wget *| zsh*)",
    "Read(~/.ssh/**)",
    "Read(~/.aws/**)",
    "Read(~/.gnupg/**)",
    "Read(~/.kube/**)",
    "Read(~/.netrc)",
    "Read(~/.docker/config.json)",
];

/// Denied while the session may publish: forced, deleting and protected-branch pushes, the
/// bypass of branch protection, and the `gh` commands that change the repository, its secrets
/// or the account.
pub const DENY_PUBLISH: &[&str] = &[
    "Bash(git push *--force*)",
    "Bash(git push *--mirror*)",
    "Bash(git push *--delete*)",
    "Bash(git push -f*)",
    "Bash(git push * -f*)",
    "Bash(git push -d*)",
    "Bash(git push * -d)",
    "Bash(git push * -d *)",
    "Bash(git push * +*)",
    "Bash(git push * main)",
    "Bash(git push * main *)",
    "Bash(git push *:main)",
    "Bash(git push *:main *)",
    "Bash(git push *:refs/heads/main*)",
    "Bash(git push * refs/heads/main*)",
    "Bash(git push * master)",
    "Bash(git push * master *)",
    "Bash(git push *:master)",
    "Bash(git push *:master *)",
    "Bash(git push *:refs/heads/master*)",
    "Bash(git push * refs/heads/master*)",
    "Bash(gh pr merge *--admin*)",
    "Bash(gh repo delete*)",
    "Bash(gh repo edit*)",
    "Bash(gh repo archive*)",
    "Bash(gh repo rename*)",
    "Bash(gh release*)",
    "Bash(gh workflow*)",
    "Bash(gh secret*)",
    "Bash(gh variable*)",
    "Bash(gh auth*)",
    "Bash(gh ssh-key*)",
    "Bash(gh gpg-key*)",
    "Bash(gh api *-X*)",
    "Bash(gh api *--method*)",
    "Bash(gh api *-f *)",
    "Bash(gh api *-F *)",
    "Bash(gh api *--field*)",
    "Bash(gh api *--raw-field*)",
    "Bash(gh api *--input*)",
];

/// Denied while the session may not publish: nothing leaves the machine through git or `gh`.
pub const DENY_NO_PUBLISH: &[&str] = &["Bash(git push:*)", "Bash(gh:*)"];

pub const ALLOWED_DOMAINS: &[&str] = &[
    "crates.io",
    "static.crates.io",
    "index.crates.io",
    "registry.npmjs.org",
    "registry.yarnpkg.com",
    "github.com",
];

/// The hosts `gh` and the pull request flow need on top of `ALLOWED_DOMAINS`.
pub const PUBLISH_DOMAINS: &[&str] = &[
    "api.github.com",
    "uploads.github.com",
    "codeload.github.com",
    "*.githubusercontent.com",
    ACTIONS_LOG_DOMAIN,
];

/// Where `gh run view --log-failed` and `gh run view --job <id> --log` download a GitHub
/// Actions log from: Azure Blob storage accounts named `productionresultssa<N>`, where `<N>`
/// changes from job to job, so only a leading wildcard covers them. Without it a session cannot
/// read why its CI failed and fixes by guessing. The wildcard lets the session reach any Azure
/// storage account, which could also carry data out, so it is the only such host and a user can
/// drop it with `"!*.blob.core.windows.net"` in the `allowedDomains` of `agent-policy.json`.
pub const ACTIONS_LOG_DOMAIN: &str = "*.blob.core.windows.net";

/// Folders below the home directory that cargo, pnpm and npm write to: the first list is for
/// every platform, the others add the platform's own pnpm folders.
pub const CACHE_DIRS: &[&str] = &[
    ".cargo/registry",
    ".cargo/git",
    ".cargo/.package-cache",
    ".npm",
];
pub const CACHE_DIRS_MACOS: &[&str] = &["Library/pnpm", "Library/Caches/pnpm"];
pub const CACHE_DIRS_LINUX: &[&str] = &[".local/share/pnpm", ".cache/pnpm"];

/// Folders below the home directory with credentials the session never needs to read.
pub const DENY_READ_DIRS: &[&str] = &[".aws", ".gnupg", ".kube", ".netrc"];

/// Whether `command` is matched by a `Bash(...)` rule. `Bash(prefix:*)` matches the command
/// `prefix` and every command that continues it after a space; any other body is a glob where
/// `*` stands for any text.
pub fn bash_rule_matches(rule: &str, command: &str) -> bool {
    let Some(body) = rule
        .strip_prefix("Bash(")
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return false;
    };
    if let Some(prefix) = body.strip_suffix(":*") {
        return command == prefix
            || command
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with(' '));
    }
    glob(body, command)
}

fn glob(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, tail)) => {
            let Some(rest) = text.strip_prefix(head) else {
                return false;
            };
            if tail.is_empty() {
                return true;
            }
            (0..=rest.len())
                .filter(|&at| rest.is_char_boundary(at))
                .any(|at| glob(tail, &rest[at..]))
        }
    }
}
