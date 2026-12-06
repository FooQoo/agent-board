//! What a session started by the board may do: the permission table of every provider.
//!
//! It holds the Claude Code policy below, the network and subagent switches of a Codex
//! session ([`codex_network`], [`subagents`]), and the user's settings they share ([`user`]).
//!
//! A Claude Code session runs inside Claude Code's own OS sandbox: writes are limited to the card's
//! worktree, the data directory, the main repository's git directory, the temp directory and
//! the tool caches, and the network is limited to a list of hosts and the local board server.
//! Inside it, commands run without a prompt (`autoAllowBashIfSandboxed`), so the session is
//! not stopped by every tool a user's machine has. A deny list adds a guard rail against
//! obviously dangerous commands; the sandbox is the real containment.
//!
//! Where the sandbox is not available, or the user turned it off, the session runs on the
//! fixed allow-list instead and the reason is written to the board's stderr as
//! `agboard-policy: fallback because ...`. The user can change the defaults in
//! `<data dir>/agent-policy.json` (see [`user`]).

pub(crate) mod codex_network;
mod rules;
pub(crate) mod subagents;
mod user;

#[cfg(test)]
pub(crate) mod tests;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub use rules::{CLAUDE_EXECUTION_ALLOWED_TOOLS, bash_rule_matches};
pub use user::{FILE_NAME, UserPolicy};

#[cfg(not(test))]
use crate::system::worktree::sandbox::linked_git_dirs;

/// The facts of one launch the policy depends on.
pub struct PolicyEnv {
    pub workspace: PathBuf,
    pub data_dir: PathBuf,
    pub home: PathBuf,
    pub temp: PathBuf,
    /// The main repository's git directory when the workspace is a linked worktree.
    pub git_common: Option<PathBuf>,
    /// The ssh agent socket, which an ssh remote needs to push.
    pub ssh_auth_sock: Option<String>,
    pub macos: bool,
}

/// How the session is launched.
#[derive(Debug, PartialEq, Eq)]
pub enum Launch {
    Sandboxed {
        settings: String,
    },
    Fallback {
        reason: String,
        allowed_tools: Vec<String>,
        settings: String,
    },
}

impl Launch {
    /// The flags to put before `--permission-mode`. `--allowedTools` is variadic, so the flag
    /// that follows it keeps the next argument from being read as one more tool.
    pub fn args(&self) -> Vec<String> {
        match self {
            Self::Sandboxed { settings } => vec!["--settings".into(), settings.clone()],
            Self::Fallback {
                allowed_tools,
                settings,
                ..
            } => vec![
                "--allowedTools".into(),
                allowed_tools.join(","),
                "--settings".into(),
                settings.clone(),
            ],
        }
    }
}

/// The commands of the fallback allow-list.
pub fn allowed_tools(user: &UserPolicy) -> Vec<String> {
    let publish: &[&str] = if user.publish {
        rules::PUBLISH_ALLOWED_TOOLS
    } else {
        &[]
    };
    [rules::CLAUDE_EXECUTION_ALLOWED_TOOLS, publish]
        .into_iter()
        .flatten()
        .map(|rule| (*rule).to_owned())
        .chain(user.allow.iter().cloned())
        .collect()
}

/// The deny rules: the built-in ones for what the policy allows, then the user's.
pub fn deny_rules(user: &UserPolicy) -> Vec<String> {
    let by_publish = if user.publish {
        rules::DENY_PUBLISH
    } else {
        rules::DENY_NO_PUBLISH
    };
    unique(
        rules::DENY_ALWAYS
            .iter()
            .chain(by_publish)
            .map(|rule| (*rule).to_owned())
            .chain(user.deny.iter().cloned()),
    )
}

fn unique(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = Vec::new();
    for item in items {
        if !seen.contains(&item) {
            seen.push(item);
        }
    }
    seen
}

fn expand(home: &Path, path: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest).to_string_lossy().into_owned(),
        None => path.to_owned(),
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn write_roots(env: &PolicyEnv, user: &UserPolicy) -> Vec<String> {
    let platform = if env.macos {
        rules::CACHE_DIRS_MACOS
    } else {
        rules::CACHE_DIRS_LINUX
    };
    let caches = rules::CACHE_DIRS
        .iter()
        .chain(platform)
        .map(|dir| text(&env.home.join(dir)));
    unique(
        [text(&env.workspace), text(&env.data_dir)]
            .into_iter()
            .chain(env.git_common.iter().map(|dir| text(dir)))
            .chain([text(&env.temp)])
            .chain(caches)
            .chain(user.allow_write.iter().map(|path| expand(&env.home, path))),
    )
}

/// The hosts a sandboxed session may reach: the built-in ones for what the policy allows, then
/// the user's. An entry of the user's `allowedDomains` that starts with `!` adds nothing and
/// removes that host from the list instead, so a built-in host can be turned off.
fn allowed_domains(user: &UserPolicy) -> Vec<String> {
    let publish = if user.publish {
        rules::PUBLISH_DOMAINS
    } else {
        &[]
    };
    let removed: Vec<&str> = user
        .allowed_domains
        .iter()
        .filter_map(|host| host.strip_prefix('!'))
        .collect();
    unique(
        rules::ALLOWED_DOMAINS
            .iter()
            .chain(publish)
            .map(|host| (*host).to_owned())
            .chain(
                user.allowed_domains
                    .iter()
                    .filter(|host| !host.starts_with('!'))
                    .cloned(),
            ),
    )
    .into_iter()
    .filter(|host| !removed.contains(&host.as_str()))
    .collect()
}

/// The settings of a sandboxed session, as the JSON `claude --settings` takes.
fn sandbox_settings(env: &PolicyEnv, user: &UserPolicy) -> Value {
    let domains = allowed_domains(user);
    let mut network = json!({ "allowedDomains": domains, "allowLocalBinding": true });
    if let (true, Some(socket)) = (user.publish, &env.ssh_auth_sock) {
        network["allowUnixSockets"] = json!([socket]);
    }
    let deny_read: Vec<String> = rules::DENY_READ_DIRS
        .iter()
        .map(|dir| text(&env.home.join(dir)))
        .collect();
    let mut sandbox = json!({
        "enabled": true,
        "autoAllowBashIfSandboxed": true,
        "allowUnsandboxedCommands": false,
        "failIfUnavailable": true,
        "filesystem": { "allowWrite": write_roots(env, user), "denyRead": deny_read },
        "network": network,
    });
    if user.publish && env.macos {
        // `gh` is a Go program: on macOS it verifies TLS through a system service the
        // sandbox otherwise blocks.
        sandbox["enableWeakerNetworkIsolation"] = json!(true);
    }
    let script_runners = if user.allow_script_runners {
        rules::SANDBOX_SCRIPT_RUNNERS
    } else {
        &[]
    };
    let allow = unique(
        script_runners
            .iter()
            .map(|rule| (*rule).to_owned())
            .chain(user.allow.iter().cloned()),
    );
    json!({
        "sandbox": sandbox,
        "permissions": {
            "allow": allow,
            "deny": deny_rules(user),
            "additionalDirectories": [text(&env.data_dir)],
        },
    })
}

/// Decide the launch of an execution session. `support` is whether the sandbox can run here,
/// with the reason when it cannot.
pub fn plan(env: &PolicyEnv, user: &UserPolicy, support: Result<(), String>) -> Launch {
    let support = match (user.sandbox, support) {
        (false, _) => Err(format!("{} sets \"sandbox\" to \"off\"", FILE_NAME)),
        (true, support) => support,
    };
    match support {
        Ok(()) => Launch::Sandboxed {
            settings: sandbox_settings(env, user).to_string(),
        },
        Err(reason) => Launch::Fallback {
            reason,
            allowed_tools: allowed_tools(user),
            settings: json!({ "permissions": { "deny": deny_rules(user) } }).to_string(),
        },
    }
}

#[cfg(test)]
pub(crate) use tests::{launch_with, user_policy};

/// The launch of an execution session in `workspace`, with the policy file read here. Only an
/// agent that the board did not start reads it this way; a launch of the board's gets its
/// flags from the board (see `execution::acp::Permissions`).
pub fn launch_for(workspace: &Path) -> Launch {
    launch_with(workspace, None, &user_policy(None))
}

/// Whether the platform's sandbox runs, checked once per process.
#[cfg(not(test))]
fn probe() -> Result<(), String> {
    use std::process::{Command, Stdio};
    static RESULT: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    RESULT
        .get_or_init(|| {
            let (program, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
                (
                    "sandbox-exec",
                    &["-p", "(version 1)(allow default)", "true"],
                )
            } else if cfg!(target_os = "linux") {
                ("bwrap", &["--ro-bind", "/", "/", "true"])
            } else {
                return Err("the platform has no supported sandbox".to_owned());
            };
            let ran = Command::new(program)
                .args(args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            match ran {
                Ok(status) if status.success() => Ok(()),
                Ok(status) => Err(format!("the sandbox probe `{program}` failed ({status})")),
                Err(error) => Err(format!("the sandbox tool `{program}` is missing ({error})")),
            }
        })
        .clone()
}

/// The data directory whose policy file applies: `given`, else the one in use.
#[cfg(not(test))]
fn data_dir_or_current(given: Option<&Path>) -> Option<PathBuf> {
    given
        .map(Path::to_path_buf)
        .or_else(|| crate::paths::data_dir().ok())
}

/// The user's policy file in `data_dir` (the data directory in use when `None`), read once for
/// a launch: the board's verdicts and the flags of the agent's start both come from it. Notes
/// about the file go to stderr. Tests get the policy `tests::set_user_policy` gave instead.
#[cfg(not(test))]
pub fn user_policy(data_dir: Option<&Path>) -> UserPolicy {
    let Some(dir) = data_dir_or_current(data_dir) else {
        return UserPolicy::default();
    };
    let loaded = user::load(&dir);
    for note in &loaded.notes {
        eprintln!("agboard-policy: {note}");
    }
    loaded.policy
}

/// The launch of an execution session in `workspace` under `user`, from the real machine. The
/// fallback reason goes to stderr. Tests get a fixed machine instead (see
/// `tests::launch_with`), so that no test depends on the host.
#[cfg(not(test))]
pub fn launch_with(workspace: &Path, data_dir: Option<&Path>, user: &UserPolicy) -> Launch {
    let Some(data_dir) = data_dir_or_current(data_dir) else {
        return fallback_without_data_dir(user);
    };
    let env = PolicyEnv {
        workspace: workspace.to_path_buf(),
        git_common: linked_git_dirs(workspace).map(|(_, common)| common),
        data_dir,
        home: dirs::home_dir().unwrap_or_default(),
        temp: std::env::temp_dir(),
        ssh_auth_sock: std::env::var("SSH_AUTH_SOCK")
            .ok()
            .filter(|s| !s.is_empty()),
        macos: cfg!(target_os = "macos"),
    };
    let launch = plan(&env, user, probe());
    if let Launch::Fallback { reason, .. } = &launch {
        eprintln!("agboard-policy: fallback because {reason}");
    }
    launch
}

#[cfg(not(test))]
fn fallback_without_data_dir(user: &UserPolicy) -> Launch {
    eprintln!("agboard-policy: fallback because the data directory cannot be found");
    Launch::Fallback {
        reason: "the data directory cannot be found".to_owned(),
        allowed_tools: allowed_tools(user),
        settings: json!({ "permissions": { "deny": deny_rules(user) } }).to_string(),
    }
}

/// The user's policy file in `data_dir`, read with no notes; the defaults when it is missing or
/// cannot be read. The server reads it this way for a decision outside a launch, such as
/// whether a session is told to publish.
pub fn user_policy_in(data_dir: &Path) -> UserPolicy {
    user::load(data_dir).policy
}
