//! Answering `session/request_permission`. Nobody can answer a prompt of a session the board
//! started, so the board decides from the same policy the Claude Code launch uses (see
//! `scheduler::claude_policy`), in this one place. A shell command is denied when one of the
//! deny rules matches. Inside the sandbox of our own Claude and Codex agents the OS contains
//! the session, so every other command is allowed, chained, piped or redirected as it is, and
//! the deny rules see each command it runs (`deny`). Outside it (Antigravity, a Claude run
//! that fell back to the allow-list) a command is allowed only when it is one command that
//! starts with one of the allow-list's commands or is one of the read-only commands
//! (`shell::READ_ONLY_COMMANDS`). File edits are allowed in an execution session
//! (`acceptEdits`), reads and searches always, and everything else is denied and reported as a
//! denied tool, with the reason the agent is told.

use serde_json::Value;

use super::deny;
use super::shell::{READ_ONLY_COMMANDS, read_only_allowed, words};
use crate::rap::SessionPhase;
use crate::rap::scheduler::claude_policy::{
    UserPolicy, allowed_tools, bash_rule_matches, current_user_policy, deny_rules,
};

/// What the policy says about one permission request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Allow,
    Deny(Denial),
}

/// A denied request: the name the run records as a denied tool, what was asked (the command,
/// else the tool call's title), and why.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Denial {
    pub(super) tool: String,
    pub(super) subject: String,
    pub(super) reason: Reason,
}

/// Why a request was denied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reason {
    /// The command chains, pipes, redirects or substitutes another outside quotes.
    Chained,
    /// One of the deny rules matches the command.
    DenyRule,
    /// The command is not one of the allowed commands.
    NotListed,
    /// A planning session does not edit files.
    Planning,
    /// The edit asks to write outside the workspace.
    NewRoot,
    /// The board cannot tell what the tool does.
    UnknownTool,
}

impl Reason {
    pub(super) fn english(self) -> &'static str {
        match self {
            Self::Chained => {
                "it chains, pipes, redirects or substitutes another command outside quotes"
            }
            Self::DenyRule => "the board's policy forbids it",
            Self::NotListed => "it is not one of the allowed commands",
            Self::Planning => "a planning session does not edit files",
            Self::NewRoot => "it writes outside the workspace",
            Self::UnknownTool => "the board cannot approve this tool",
        }
    }

    pub(super) fn japanese(self) -> &'static str {
        match self {
            Self::Chained => {
                "引用符の外で、連結、パイプ、リダイレクト、コマンドの置き換えをしている"
            }
            Self::DenyRule => "ボードの方針で禁止されている",
            Self::NotListed => "許可されたコマンドではない",
            Self::Planning => "計画のセッションでは、ファイルを編集しない",
            Self::NewRoot => "作業場所の外に書き込む",
            Self::UnknownTool => "ボードが許可できないツール",
        }
    }
}

/// The kind of tool a request is for, as ACP names it (`kind` of the tool call).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Read,
    Edit,
    Execute,
    Think,
    Search,
    Other,
}

impl Kind {
    pub(super) fn parse(kind: Option<&str>) -> Self {
        match kind {
            Some("read") => Self::Read,
            Some("edit" | "delete" | "move") => Self::Edit,
            Some("execute") => Self::Execute,
            Some("think") => Self::Think,
            Some("search") => Self::Search,
            _ => Self::Other,
        }
    }

    /// The kind of a request, whichever way its agent describes it: the `kind` of the tool
    /// call when it names one, else the agent's own tool name (see `TOOL_KINDS`). A request
    /// that says neither is `Other`, which is denied.
    pub(super) fn of(kind: Option<&str>, tool_name: Option<&str>) -> Self {
        match Self::parse(kind) {
            Self::Other => tool_name
                .and_then(|name| {
                    TOOL_KINDS
                        .iter()
                        .find(|(known, _)| known.eq_ignore_ascii_case(name))
                })
                .map_or(Self::Other, |(_, kind)| *kind),
            known => known,
        }
    }
}

/// The tools an agent names itself, by kind: Claude Code's, and Codex's (`shell`,
/// `exec_command`, `apply_patch`). Only the tools whose kind is certain are listed; an
/// unlisted tool such as `WebFetch` stays `Other` and is denied.
const TOOL_KINDS: &[(&str, Kind)] = &[
    ("Bash", Kind::Execute),
    ("shell", Kind::Execute),
    ("local_shell", Kind::Execute),
    ("exec_command", Kind::Execute),
    ("command", Kind::Execute),
    ("Edit", Kind::Edit),
    ("MultiEdit", Kind::Edit),
    ("Write", Kind::Edit),
    ("NotebookEdit", Kind::Edit),
    ("apply_patch", Kind::Edit),
    ("Read", Kind::Read),
    ("Glob", Kind::Search),
    ("Grep", Kind::Search),
    ("LS", Kind::Search),
];

/// The command prefixes of the allow-list: `Bash(cargo:*)` allows `cargo`, `Bash(git status:*)`
/// allows `git status`.
fn allowed_prefixes(user: &UserPolicy) -> Vec<String> {
    allowed_tools(user)
        .into_iter()
        .filter_map(|tool| {
            tool.strip_prefix("Bash(")
                .and_then(|rest| rest.strip_suffix(":*)"))
                .map(str::to_owned)
        })
        .collect()
}

/// The shell command of a tool call's raw input: a string, or an argument vector such as
/// `["bash", "-lc", "cargo test"]`, whose script is the last element after `-c` or `-lc`. The
/// field is `command` (Claude, Codex's shell) or `cmd` (Codex's `exec_command`).
fn command_of(raw_input: &Value) -> Option<String> {
    let command = raw_input
        .get("command")
        .or_else(|| raw_input.get("cmd"))
        .unwrap_or(raw_input);
    match command {
        Value::String(text) => Some(text.trim().to_owned()),
        Value::Array(parts) => {
            let words: Vec<&str> = parts.iter().filter_map(Value::as_str).collect();
            match words.as_slice() {
                [_, flag, script] if matches!(*flag, "-c" | "-lc" | "-ic") => {
                    Some((*script).trim().to_owned())
                }
                _ => Some(words.join(" ")),
            }
        }
        _ => None,
    }
}

/// Whether a command is one command of the allow-list, or one of the read-only commands, that
/// no deny rule matches; `Err` says why not. A command that chains, pipes, redirects or
/// substitutes another outside quotes is never allowed: the lists name single commands. The
/// rules are matched against the command as written and with its quotes taken off, so quoting
/// a word does not slip past a deny rule.
fn command_allowed(command: &str, sandboxed: bool) -> Result<(), Reason> {
    if sandboxed {
        return if deny::denied(&current_user_policy(), command) {
            Err(Reason::DenyRule)
        } else {
            Ok(())
        };
    }
    let words = words(command).ok_or(Reason::Chained)?;
    let plain = words.join(" ");
    let user = current_user_policy();
    if deny_rules(&user)
        .iter()
        .any(|rule| bash_rule_matches(rule, command) || bash_rule_matches(rule, &plain))
    {
        return Err(Reason::DenyRule);
    }
    let listed = allowed_prefixes(&user).iter().any(|prefix| {
        plain == *prefix
            || plain
                .strip_prefix(prefix.as_str())
                .is_some_and(|rest| rest.starts_with(' '))
    });
    if listed || read_only_allowed(&words) {
        Ok(())
    } else {
        Err(Reason::NotListed)
    }
}

/// The commands a session may run, as the agent is told when one of its commands is denied.
pub(super) fn allowed_commands() -> Vec<String> {
    let mut commands = allowed_prefixes(&current_user_policy());
    commands.extend(READ_ONLY_COMMANDS.iter().map(|c| (*c).to_owned()));
    commands
}

/// The name a denied tool is recorded under. A shell command is `Bash` whichever agent ran
/// it, so the same denied command is the same entry for every provider; any other tool keeps
/// the agent's own name.
fn denied_name(kind: Kind, tool_name: Option<&str>, title: Option<&str>) -> String {
    if kind == Kind::Execute {
        return "Bash".to_owned();
    }
    if let Some(name) = tool_name {
        return name.to_owned();
    }
    match kind {
        Kind::Edit => "Edit".to_owned(),
        _ => title.unwrap_or("tool").to_owned(),
    }
}

/// Decide a permission request. `sandboxed` says the session runs inside an OS sandbox that
/// the board set up. `tool_name` is the adapter's own name for the tool when it gives one
/// (`_meta.claudeCode.toolName`).
pub(super) fn decide(
    phase: SessionPhase,
    sandboxed: bool,
    kind: Kind,
    raw_input: Option<&Value>,
    title: Option<&str>,
    tool_name: Option<&str>,
) -> Verdict {
    let command = (kind == Kind::Execute)
        .then(|| {
            raw_input
                .and_then(command_of)
                .or_else(|| title.map(str::to_owned))
        })
        .flatten();
    let allowed = match kind {
        Kind::Read | Kind::Search | Kind::Think => Ok(()),
        Kind::Edit if phase != SessionPhase::Execution => Err(Reason::Planning),
        // An edit that asks for a new writable root (`grantRoot`, Codex's request to write
        // outside its sandbox) is an escalation, never part of an ordinary edit.
        Kind::Edit => {
            if raw_input.is_none_or(|input| input.get("grantRoot").is_none_or(Value::is_null)) {
                Ok(())
            } else {
                Err(Reason::NewRoot)
            }
        }
        Kind::Execute => command
            .as_deref()
            .map_or(Err(Reason::NotListed), |command| {
                command_allowed(command, sandboxed)
            }),
        Kind::Other => Err(Reason::UnknownTool),
    };
    match allowed {
        Ok(()) => Verdict::Allow,
        Err(reason) => Verdict::Deny(Denial {
            tool: denied_name(kind, tool_name, title),
            subject: command
                .or_else(|| title.map(str::to_owned))
                .or_else(|| tool_name.map(str::to_owned))
                .unwrap_or_default(),
            reason,
        }),
    }
}

#[cfg(test)]
#[path = "policy_sandbox_tests.rs"]
mod sandbox_tests;
#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
