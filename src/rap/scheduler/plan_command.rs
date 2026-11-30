//! The command line of the planning run a request without a target card starts.
//!
//! The session registers its plan on the board itself (an epic and tasks in Backlog) and
//! never edits the repository, so it is not the plan-revision flow of `build_provider_command`.

use std::path::Path;

use super::Provider;
use super::providers::ProviderCommand;

/// What a planning session of a request may run without approval: the board commands, and
/// read-only looks at the repository. Everything else is denied, because nobody can approve it.
pub const CLAUDE_REQUEST_PLAN_ALLOWED_TOOLS: &[&str] = &[
    "Bash(rap:*)",
    "Read",
    "Grep",
    "Glob",
    "Bash(ls:*)",
    "Bash(git status:*)",
    "Bash(git log:*)",
    "Bash(git diff:*)",
    "Bash(git show:*)",
];

/// The command for the planning run of a request. `data_dir` is the board's data area: Codex
/// can write it only when it is a writable root of its sandbox.
pub fn build_request_plan_command(
    provider: Provider,
    native_id: Option<&str>,
    workspace: &Path,
    data_dir: &Path,
    prompt: &str,
) -> ProviderCommand {
    match provider {
        Provider::Codex => {
            let args = match native_id {
                Some(id) => vec!["exec", "resume", id, "--json", prompt],
                None => {
                    return ProviderCommand {
                        program: "codex".into(),
                        args: vec![
                            "exec".into(),
                            "--json".into(),
                            "-s".into(),
                            "workspace-write".into(),
                            "--add-dir".into(),
                            data_dir.to_string_lossy().into_owned(),
                            "-C".into(),
                            workspace.to_string_lossy().into_owned(),
                            prompt.into(),
                        ],
                    };
                }
            };
            ProviderCommand {
                program: "codex".into(),
                args: args.into_iter().map(Into::into).collect(),
            }
        }
        // An external provider is started by the ACP driver, which reads its registry entry.
        Provider::External(id) => ProviderCommand {
            program: id.slug().to_owned(),
            args: Vec::new(),
        },
        Provider::ClaudeCode => {
            let mut args: Vec<String> = vec!["-p".into()];
            if let Some(id) = native_id {
                args.extend(["--resume".into(), id.to_owned()]);
            }
            // `--allowedTools` is variadic, so the flags after it end its list and the prompt
            // follows `--`.
            args.extend([
                "--allowedTools".into(),
                CLAUDE_REQUEST_PLAN_ALLOWED_TOOLS.join(","),
                "--permission-mode".into(),
                "plan".into(),
                "--output-format".into(),
                "stream-json".into(),
                "--verbose".into(),
                "--".into(),
                prompt.to_owned(),
            ]);
            ProviderCommand {
                program: "claude".into(),
                args,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_plans_in_plan_mode_with_the_board_commands_and_the_prompt_after_the_separator() {
        let cmd = build_request_plan_command(
            Provider::ClaudeCode,
            None,
            Path::new("/w"),
            Path::new("/d"),
            "Plan it.",
        );
        assert_eq!(cmd.program, "claude");
        let at = |flag: &str| cmd.args.iter().position(|a| a == flag).unwrap();
        assert_eq!(cmd.args[at("--permission-mode") + 1], "plan");
        assert!(cmd.args[at("--allowedTools") + 1].contains("Bash(rap:*)"));
        assert!(!cmd.args[at("--allowedTools") + 1].contains("Edit"));
        assert_eq!(&cmd.args[cmd.args.len() - 2..], ["--", "Plan it."]);
        assert!(at("--allowedTools") < at("--permission-mode"));
    }

    #[test]
    fn claude_resumes_the_same_session() {
        let cmd = build_request_plan_command(
            Provider::ClaudeCode,
            Some("abc"),
            Path::new("/w"),
            Path::new("/d"),
            "Plan it.",
        );
        let at = cmd.args.iter().position(|a| a == "--resume").unwrap();
        assert_eq!(cmd.args[at + 1], "abc");
    }

    #[test]
    fn codex_may_write_the_data_area_and_resumes_by_thread() {
        let fresh = build_request_plan_command(
            Provider::Codex,
            None,
            Path::new("/w"),
            Path::new("/d"),
            "Plan it.",
        );
        let at = fresh.args.iter().position(|a| a == "--add-dir").unwrap();
        assert_eq!(fresh.args[at + 1], "/d");
        assert!(fresh.args.contains(&"workspace-write".to_owned()));
        let resumed = build_request_plan_command(
            Provider::Codex,
            Some("t1"),
            Path::new("/w"),
            Path::new("/d"),
            "Plan it.",
        );
        assert_eq!(&resumed.args[..3], ["exec", "resume", "t1"]);
    }
}
