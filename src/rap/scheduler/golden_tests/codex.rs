use std::path::PathBuf;

use super::*;

#[test]
fn codex_one_shot_launches() {
    use Provider::Codex as P;
    let exec = one_shot(&request(P, SessionPhase::Execution, None), "go");
    assert_eq!(
        argv(&exec),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "workspace-write",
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
            "tid",
            "--json",
            "go"
        ]
    );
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
            ["codex", "app-server", "--listen", "stdio://"]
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
