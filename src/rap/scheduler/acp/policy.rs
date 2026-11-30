//! Answering `session/request_permission`. Nobody can answer a prompt of a session the board
//! started, so the board decides from the same policy the Claude Code launch uses (see
//! `scheduler::claude_policy`): a shell command is denied when one of the deny rules matches,
//! and otherwise allowed when it starts with one of the allow-list's commands. File edits are
//! allowed in an execution session (`acceptEdits`), reads and searches always, and everything
//! else is denied and reported as a denied tool.

use serde_json::Value;

use crate::rap::SessionPhase;
use crate::rap::scheduler::claude_policy::{
    UserPolicy, allowed_tools, bash_rule_matches, current_user_policy, deny_rules,
};

/// What the policy says about one permission request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Allow,
    /// Denied; the name is what the run records as a denied tool.
    Deny(String),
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

/// Whether a command is one command of the allow-list that no deny rule matches. A command
/// that chains, pipes, redirects or substitutes another is never allowed: the list names
/// single commands.
fn command_allowed(command: &str) -> bool {
    if command.contains([';', '|', '&', '>', '<', '`', '\n']) || command.contains("$(") {
        return false;
    }
    let user = current_user_policy();
    if deny_rules(&user)
        .iter()
        .any(|rule| bash_rule_matches(rule, command))
    {
        return false;
    }
    allowed_prefixes(&user).iter().any(|prefix| {
        command == prefix
            || command
                .strip_prefix(prefix.as_str())
                .is_some_and(|rest| rest.starts_with(' '))
    })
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

/// Decide a permission request. `tool_name` is the adapter's own name for the tool when it
/// gives one (`_meta.claudeCode.toolName`).
pub(super) fn decide(
    phase: SessionPhase,
    kind: Kind,
    raw_input: Option<&Value>,
    title: Option<&str>,
    tool_name: Option<&str>,
) -> Verdict {
    let allowed = match kind {
        Kind::Read | Kind::Search | Kind::Think => true,
        // An edit that asks for a new writable root (`grantRoot`, Codex's request to write
        // outside its sandbox) is an escalation, never part of an ordinary edit.
        Kind::Edit => {
            phase == SessionPhase::Execution
                && raw_input.is_none_or(|input| input.get("grantRoot").is_none_or(Value::is_null))
        }
        Kind::Execute => {
            let command = raw_input
                .and_then(command_of)
                .or_else(|| title.map(str::to_owned));
            command.is_some_and(|c| command_allowed(&c))
        }
        Kind::Other => false,
    };
    if allowed {
        Verdict::Allow
    } else {
        Verdict::Deny(denied_name(kind, tool_name, title))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn run(command: Value) -> Verdict {
        decide(
            SessionPhase::Execution,
            Kind::Execute,
            Some(&json!({ "command": command })),
            None,
            None,
        )
    }

    #[test]
    fn commands_of_the_table_are_allowed_and_others_denied() {
        assert_eq!(run(json!("cargo test --all")), Verdict::Allow);
        assert_eq!(run(json!("git status")), Verdict::Allow);
        assert_eq!(run(json!("git commit -m x")), Verdict::Allow);
        assert_eq!(run(json!("rap message ask")), Verdict::Allow);
        assert_eq!(run(json!(["bash", "-lc", "pnpm install"])), Verdict::Allow);
        assert_eq!(run(json!("git push origin rap/x")), Verdict::Allow);
        assert_eq!(run(json!("gh pr merge 5 --merge")), Verdict::Allow);
        assert_eq!(
            run(json!("git push --force origin rap/x")),
            Verdict::Deny("Bash".into())
        );
        assert_eq!(
            run(json!("git push origin HEAD:main")),
            Verdict::Deny("Bash".into())
        );
        assert_eq!(
            run(json!("gh pr merge 5 --admin")),
            Verdict::Deny("Bash".into())
        );
        assert_eq!(
            run(json!("gh release create v1")),
            Verdict::Deny("Bash".into())
        );
        assert_eq!(run(json!("sudo ls")), Verdict::Deny("Bash".into()));
        assert_eq!(run(json!("git reset --hard")), Verdict::Deny("Bash".into()));
        assert_eq!(run(json!("cargoo build")), Verdict::Deny("Bash".into()));
        assert_eq!(run(json!("rm -rf /")), Verdict::Deny("Bash".into()));
    }

    #[test]
    fn a_chained_command_is_not_a_command_of_the_table() {
        for command in [
            "cargo test; git push",
            "cargo test && git push",
            "cargo test | sh",
            "cargo test > /etc/x",
            "cargo $(git push)",
        ] {
            assert_eq!(
                run(json!(command)),
                Verdict::Deny("Bash".into()),
                "{command}"
            );
        }
    }

    #[test]
    fn edits_need_an_execution_session_and_unknown_tools_are_denied() {
        let edit = |phase| decide(phase, Kind::Edit, None, Some("Edit a.rs"), None);
        assert_eq!(edit(SessionPhase::Execution), Verdict::Allow);
        assert_eq!(edit(SessionPhase::Planning), Verdict::Deny("Edit".into()));
        for kind in [Kind::Read, Kind::Search, Kind::Think] {
            assert_eq!(
                decide(SessionPhase::Planning, kind, None, None, None),
                Verdict::Allow
            );
        }
        assert_eq!(
            decide(
                SessionPhase::Execution,
                Kind::Other,
                None,
                Some("WebFetch"),
                Some("WebFetch")
            ),
            Verdict::Deny("WebFetch".into())
        );
    }

    #[test]
    fn an_edit_that_asks_for_a_new_writable_root_is_denied() {
        let edit = |input| {
            decide(
                SessionPhase::Execution,
                Kind::Edit,
                Some(&input),
                Some("Edit"),
                None,
            )
        };
        assert_eq!(edit(json!({"grantRoot": null})), Verdict::Allow);
        assert_eq!(
            edit(json!({"grantRoot": "/etc"})),
            Verdict::Deny("Edit".into())
        );
    }

    #[test]
    fn a_missing_command_falls_back_to_the_title() {
        let verdict = decide(
            SessionPhase::Execution,
            Kind::Execute,
            None,
            Some("cargo build"),
            None,
        );
        assert_eq!(verdict, Verdict::Allow);
    }
}
