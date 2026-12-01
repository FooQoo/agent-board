//! The command line of `codex` that the agent builds: the board's flags first, then the git
//! folders of a linked worktree, then the app-server.

use super::tests::open;
use super::*;

const NETWORK: &str = "sandbox_workspace_write.network_access=true";

#[test]
fn the_flags_of_the_board_come_before_the_app_server() {
    let flags = serde_json::json!(["-c", NETWORK, "-c", "features.multi_agent=false"]).to_string();
    let args = arguments(&open(None, "acceptEdits"), Some(flags.as_str()));
    assert_eq!(
        args,
        [
            "-c",
            NETWORK,
            "-c",
            "features.multi_agent=false",
            "app-server",
            "--listen",
            "stdio://"
        ]
    );
}

#[test]
fn a_missing_or_malformed_list_adds_nothing() {
    for flags in [
        None,
        Some(""),
        Some("not json"),
        Some("{\"a\": 1}"),
        Some("[1]"),
    ] {
        assert_eq!(
            arguments(&open(None, "acceptEdits"), flags),
            ["app-server", "--listen", "stdio://"],
            "{flags:?}"
        );
    }
}

#[test]
fn an_execution_session_in_a_linked_worktree_may_write_its_git_folders_but_a_planning_one_may_not()
{
    let root = tempfile::tempdir().unwrap();
    let common = root.path().join("repo").join(".git");
    let gitdir = common.join("worktrees").join("t1");
    for dir in ["objects", "refs", "logs"] {
        std::fs::create_dir_all(common.join(dir)).unwrap();
    }
    std::fs::create_dir_all(&gitdir).unwrap();
    let workspace = root.path().join("wt");
    std::fs::create_dir(&workspace).unwrap();
    std::fs::write(
        workspace.join(".git"),
        format!("gitdir: {}\n", gitdir.display()),
    )
    .unwrap();
    let session = |mode: &str| {
        let mut open = open(None, mode);
        open.cwd = workspace.clone();
        open
    };
    let roots = |args: &[String]| {
        args.iter()
            .find(|arg| arg.starts_with("sandbox_workspace_write.writable_roots="))
            .cloned()
    };
    let execution = roots(&arguments(&session("acceptEdits"), None)).expect("the roots");
    assert!(
        execution.contains("worktrees/t1") && execution.contains("/objects"),
        "{execution}"
    );
    // `.git/config` and `packed-refs` are never added: the sandbox keeps them read-only.
    assert!(!execution.contains("packed-refs") && !execution.contains(".git/config"));
    assert_eq!(roots(&arguments(&session("plan"), None)), None);
}
