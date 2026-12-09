//! `agboard provider ls|add|rm|test`: the registry of external ACP providers. The provider is
//! `tests/fixtures/fake_acp_agent.py`, run through `python3`; no real provider and no network.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::{Value, json};
use tempfile::tempdir;

fn fake() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_acp_agent.py")
}

/// Run `agboard provider <args>` with the fake agent configured by `env`.
fn provider(home: &Path, env: &[(&str, &str)], args: &[&str]) -> assert_cmd::assert::Assert {
    let out = home.join("fake-out");
    std::fs::create_dir_all(&out).unwrap();
    let mut command = Command::cargo_bin("agboard").unwrap();
    command
        .env("AGBOARD_HOME", home)
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("FAKE_ACP_OUT", &out)
        .envs(env.iter().copied())
        .arg("--json")
        .arg("provider")
        .args(args);
    command.assert()
}

fn json_of(assert: assert_cmd::assert::Assert) -> Value {
    serde_json::from_slice(&assert.success().get_output().stdout).unwrap()
}

fn add(home: &Path, env: &[(&str, &str)], extra: &[&str]) -> assert_cmd::assert::Assert {
    let script = fake();
    let mut args = vec!["add"];
    args.extend_from_slice(extra);
    args.extend(["--", "python3", script.to_str().unwrap()]);
    provider(home, env, &args)
}

fn registered_ids(home: &Path) -> Vec<String> {
    let reply = json_of(provider(home, &[], &["ls"]));
    reply["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn add_takes_the_id_and_label_from_what_the_provider_says() {
    let home = tempdir().unwrap();
    let info = json!({"name": "Example Agent", "title": "Example Agent CLI", "version": "1.2.3"});
    let reply = json_of(add(
        home.path(),
        &[
            ("FAKE_ACP_INFO", &info.to_string()),
            (
                "FAKE_ACP_AUTH_METHODS",
                r#"[{"id":"login","name":"Sign in"}]"#,
            ),
        ],
        &[],
    ));
    assert_eq!(reply["provider"]["id"], "example-agent");
    assert_eq!(reply["provider"]["label"], "Example Agent CLI");
    assert_eq!(reply["provider"]["tool"], "external:example-agent");
    assert_eq!(reply["initialize"]["version"], "1.2.3");
    assert_eq!(reply["initialize"]["authMethods"][0], "login (Sign in)");
    assert!(
        reply["initialize"]["capabilities"]
            .as_array()
            .unwrap()
            .contains(&json!("steering"))
    );
    // The file is what was derived, and an id taken later gets a number.
    assert_eq!(registered_ids(home.path()), ["example-agent"]);
    let again = json_of(add(
        home.path(),
        &[("FAKE_ACP_INFO", &info.to_string())],
        &[],
    ));
    assert_eq!(again["provider"]["id"], "example-agent-2");
    let third = json_of(add(
        home.path(),
        &[("FAKE_ACP_INFO", &info.to_string())],
        &[],
    ));
    assert_eq!(third["provider"]["id"], "example-agent-3");
}

#[test]
fn without_agent_info_or_with_a_failing_initialize_the_command_name_is_used() {
    let home = tempdir().unwrap();
    // No agentInfo: python3 is the command, so its name is what is left.
    let reply = json_of(add(home.path(), &[], &[]));
    assert_eq!(reply["provider"]["id"], "python3");
    assert_eq!(reply["provider"]["label"], "Python3");
    assert_eq!(reply["initialize"]["ok"], true);
    let failing = json_of(add(home.path(), &[("FAKE_ACP_INIT", "error")], &[]));
    assert_eq!(failing["provider"]["id"], "python3-2");
    assert_eq!(failing["initialize"]["ok"], false);
    assert!(
        failing["initialize"]["error"]
            .as_str()
            .unwrap()
            .contains("refused initialize")
    );
}

#[test]
fn a_reserved_name_gets_a_number_and_an_explicit_reserved_id_is_refused() {
    let home = tempdir().unwrap();
    let info = json!({"name": "codex"});
    let reply = json_of(add(
        home.path(),
        &[("FAKE_ACP_INFO", &info.to_string())],
        &[],
    ));
    assert_eq!(reply["provider"]["id"], "codex-2");
    add(home.path(), &[], &["--id", "claude-code"])
        .failure()
        .code(2);
    add(home.path(), &[], &["--id", "Bad Id"]).failure().code(2);
    // An explicit id that is taken is refused; a free one and a label override are used.
    add(home.path(), &[], &["--id", "codex-2"])
        .failure()
        .code(2);
    let reply = json_of(add(
        home.path(),
        &[],
        &["--id", "mine", "--label", "My Agent"],
    ));
    assert_eq!(reply["provider"]["id"], "mine");
    assert_eq!(reply["provider"]["label"], "My Agent");
}

#[test]
fn test_reports_the_capabilities_and_rm_removes_the_provider() {
    let home = tempdir().unwrap();
    add(
        home.path(),
        &[("FAKE_ACP_LOAD", "1"), ("FAKE_ACP_RESUME", "0")],
        &["--id", "ex"],
    )
    .success();
    let reply = json_of(provider(
        home.path(),
        &[("FAKE_ACP_LOAD", "1"), ("FAKE_ACP_RESUME", "0")],
        &["test", "ex"],
    ));
    let capabilities = reply["initialize"]["capabilities"].as_array().unwrap();
    assert!(capabilities.contains(&json!("session/load")));
    assert!(!capabilities.contains(&json!("session/resume")));
    // A provider that does not answer fails the test with exit code 1.
    provider(home.path(), &[("FAKE_ACP_INIT", "error")], &["test", "ex"])
        .failure()
        .code(1);
    provider(home.path(), &[], &["test", "missing"])
        .failure()
        .code(2);
    json_of(provider(home.path(), &[], &["rm", "ex"]));
    assert!(registered_ids(home.path()).is_empty());
    provider(home.path(), &[], &["rm", "ex"]).failure().code(2);
}

#[test]
fn a_broken_file_is_reported_and_never_overwritten() {
    let home = tempdir().unwrap();
    let database = board_core::foundation::database::documents::database_in(home.path());
    board_core::foundation::database::documents::put_for_test(&database, "providers", "{ not json");
    let reply = json_of(provider(home.path(), &[], &["ls"]));
    assert!(reply["providers"].as_array().unwrap().is_empty());
    assert!(!reply["notes"].as_array().unwrap().is_empty());
    add(home.path(), &[], &["--id", "ex"]).failure().code(2);
    assert_eq!(
        board_core::foundation::database::documents::read(&database, "providers")
            .unwrap()
            .as_deref(),
        Some("{ not json")
    );
}
