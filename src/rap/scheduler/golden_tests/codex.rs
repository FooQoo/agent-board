use std::path::PathBuf;

use super::*;

#[test]
fn codex_one_shot_launches() {
    use crate::rap::scheduler::claude_policy::{UserPolicy, tests::set_user_policy};
    use Provider::Codex as P;
    // The shape of the launch without the network flag; the default opens it (see below).
    set_user_policy(Some(UserPolicy {
        codex_publish: false,
        ..UserPolicy::default()
    }));
    let exec = one_shot(&request(P, SessionPhase::Execution, None), "go");
    assert_eq!(
        argv(&exec),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "workspace-write",
            "-c",
            "features.multi_agent=false",
            "-c",
            "features.multi_agent_v2=false",
            "-C",
            "/ws",
            "go"
        ]
    );
    let plan = one_shot(&request(P, SessionPhase::Planning, None), "go");
    assert_eq!(
        argv(&plan),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "read-only",
            "-c",
            "features.multi_agent=false",
            "-c",
            "features.multi_agent_v2=false",
            "-C",
            "/ws",
            "go"
        ]
    );
    let resume = one_shot(&request(P, SessionPhase::Execution, Some("tid")), "go");
    assert_eq!(
        argv(&resume),
        [
            "codex",
            "exec",
            "resume",
            "-c",
            "sandbox_mode=\"workspace-write\"",
            "-c",
            "features.multi_agent=false",
            "-c",
            "features.multi_agent_v2=false",
            "tid",
            "--json",
            "go"
        ]
    );
    let plan_resume = one_shot(&request(P, SessionPhase::Planning, Some("tid")), "go");
    assert_eq!(
        argv(&plan_resume),
        [
            "codex",
            "exec",
            "resume",
            "-c",
            "sandbox_mode=\"read-only\"",
            "-c",
            "features.multi_agent=false",
            "-c",
            "features.multi_agent_v2=false",
            "tid",
            "--json",
            "go"
        ]
    );
    set_user_policy(None);
}

#[test]
fn codex_live_launch_is_the_app_server_for_fresh_and_resumed_runs() {
    for native_id in [None, Some("tid")] {
        let command = live(&request(
            Provider::Codex,
            SessionPhase::Execution,
            native_id,
        ));
        assert_eq!(
            argv(&command),
            [
                "codex",
                "-c",
                "features.multi_agent=false",
                "-c",
                "features.multi_agent_v2=false",
                "app-server",
                "--listen",
                "stdio://"
            ]
        );
    }
}

#[test]
fn codex_request_plan_launches() {
    let ws = PathBuf::from("/ws");
    let data = PathBuf::from("/data");
    let fresh = request_plan(Provider::Codex, None, &ws, &data, "brief");
    assert_eq!(
        argv(&fresh),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "workspace-write",
            "--add-dir",
            "/data",
            "-C",
            "/ws",
            "brief"
        ]
    );
    let resumed = request_plan(Provider::Codex, Some("tid"), &ws, &data, "brief");
    assert_eq!(
        argv(&resumed),
        ["codex", "exec", "resume", "tid", "--json", "brief"]
    );
}

/// By default an execution session gets the network flag, after the git roots and before the
/// working directory, so it can push and open its pull request; planning gets none, and so does
/// a policy with `"codexPublish": false` or `"publish": false`.
#[test]
fn codex_execution_gets_the_network_unless_the_policy_opts_out() {
    use crate::rap::scheduler::claude_policy::{UserPolicy, tests::set_user_policy};
    use Provider::Codex as P;
    let flag = "sandbox_workspace_write.network_access=true";
    set_user_policy(None);
    let exec = one_shot(&request(P, SessionPhase::Execution, None), "go");
    assert_eq!(
        argv(&exec),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "workspace-write",
            "-c",
            flag,
            "-c",
            "features.multi_agent=false",
            "-c",
            "features.multi_agent_v2=false",
            "-C",
            "/ws",
            "go"
        ]
    );
    let resume = one_shot(&request(P, SessionPhase::Execution, Some("tid")), "go");
    assert_eq!(
        argv(&resume),
        [
            "codex",
            "exec",
            "resume",
            "-c",
            "sandbox_mode=\"workspace-write\"",
            "-c",
            flag,
            "-c",
            "features.multi_agent=false",
            "-c",
            "features.multi_agent_v2=false",
            "tid",
            "--json",
            "go"
        ]
    );
    let plan = one_shot(&request(P, SessionPhase::Planning, None), "go");
    assert!(!argv(&plan).contains(&flag), "{:?}", argv(&plan));
    for off in [
        UserPolicy {
            publish: false,
            ..UserPolicy::default()
        },
        UserPolicy {
            codex_publish: false,
            ..UserPolicy::default()
        },
    ] {
        set_user_policy(Some(off));
        let off = one_shot(&request(P, SessionPhase::Execution, None), "go");
        assert!(!argv(&off).contains(&flag), "{:?}", argv(&off));
    }
    set_user_policy(None);
}
