use std::path::Path;

use super::redact::{Redactions, Redactor};

fn redactor() -> Redactor {
    Redactor::new(
        Redactions::default()
            .path(Path::new("/work/space/repo"), "<WORKSPACE>")
            .path(Path::new("/home/someone"), "<HOME>")
            .word("someone", "<USER>")
            .secret("hunter2hunter2"),
    )
}

#[test]
fn paths_names_and_secrets_become_placeholders() {
    let mut r = redactor();
    let line = r#"{"cwd":"/work/space/repo/src","home":"/home/someone/.cfg","by":"someone","k":"hunter2hunter2"}"#;
    assert_eq!(
        r.redact_line(line),
        r#"{"cwd":"<WORKSPACE>/src","home":"<HOME>/.cfg","by":"<USER>","k":"<REDACTED>"}"#
    );
}

#[test]
fn tokens_emails_and_bearer_credentials_are_hidden() {
    let mut r = redactor();
    let out = r.redact_line(
        "gho_abcdefghijklmnop sk-ant-api03-abcdefgh ghp_short Authorization: Bearer abc.def-123 mail me@example.com task-list-of-items @types/node",
    );
    assert_eq!(
        out,
        "<REDACTED> <REDACTED> ghp_short Authorization: <REDACTED> mail <EMAIL> task-list-of-items @types/node"
    );
}

#[test]
fn timestamps_are_normalized() {
    let mut r = redactor();
    let out = r.redact_line(
        r#"{"at":"2026-11-30T09:59:45.123Z","startedAt":1764496785,"durationMs":1764496785000,"x":"2026-11-30 09:59:45+09:00","p":"rollout-2026-11-30T19-34-43-x"}"#,
    );
    assert_eq!(
        out,
        r#"{"at":"<TIMESTAMP>","startedAt":0,"durationMs":1764496785000,"x":"<TIMESTAMP>","p":"rollout-<TIMESTAMP>-x"}"#
    );
}

#[test]
fn ids_get_placeholders_that_stay_the_same() {
    let mut r = redactor();
    let session = "019aaaaa-1111-7222-8333-444455556666";
    let other = "019bbbbb-1111-7222-8333-444455556666";
    let first = r.redact_line(&format!(r#"{{"session_id":"{session}","uuid":"{other}"}}"#));
    assert_eq!(first, r#"{"session_id":"<SESSION-1>","uuid":"<ID-1>"}"#);
    let again = r.redact_line(&format!(
        r#"{{"thread":{{"id":"{other}"}},"s":"{session}"}}"#
    ));
    assert_eq!(again, r#"{"thread":{"id":"<ID-1>"},"s":"<SESSION-1>"}"#);
}

#[test]
fn the_installed_configuration_of_an_init_event_is_emptied() {
    let mut r = redactor();
    let out = r.redact_line(
        r#"{"type":"system","subtype":"init","tools":["Bash","mcp__x__y"],"mcp_servers":[{"name":"mine"}],"skills":["private"]}"#,
    );
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["tools"], serde_json::json!(["Bash"]));
    assert_eq!(value["mcp_servers"], serde_json::json!([]));
    assert_eq!(value["skills"], serde_json::json!([]));
}

#[test]
fn only_the_key_of_an_id_decides_what_it_is_called() {
    let mut r = redactor();
    let id = "019aaaaa-1111-7222-8333-444455556666";
    assert_eq!(
        r.redact_line(&format!(r#"{{"hook_event":"SessionStart","uuid":"{id}"}}"#)),
        r#"{"hook_event":"SessionStart","uuid":"<ID-1>"}"#
    );
}

#[test]
fn what_a_hook_printed_and_the_machine_layout_are_blanked() {
    let mut r = redactor();
    let out = r.redact_line(
        r#"{"type":"system","subtype":"hook_response","output":"private","stdout":"private","stderr":"x","exit_code":0}"#,
    );
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["output"], "");
    assert_eq!(value["exit_code"], 0);
    let out =
        r.redact_line(r#"{"messaging_socket_path":"/tmp/x.sock","additional_directories":["/a"]}"#);
    assert!(out.contains("<SOCKET>") && out.contains("[]"));
}

fn delta(item: &str, text: &str) -> String {
    serde_json::json!({
        "method": "item/agentMessage/delta",
        "params": {"itemId": item, "delta": text},
    })
    .to_string()
}

fn pushed(r: &mut Redactor, lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        out.extend(r.push("out", line).into_iter().map(|(_, l)| l));
    }
    out.extend(r.finish().into_iter().map(|(_, l)| l));
    out
}

fn texts(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l).unwrap();
            v["params"]["delta"]
                .as_str()
                .unwrap_or("<other>")
                .to_owned()
        })
        .collect()
}

#[test]
fn a_path_split_over_streamed_pieces_is_hidden() {
    let mut r = Redactor::new(
        Redactions::default()
            .path(Path::new("/var/folders/ab/T/.tmpX"), "<TMP>")
            .path(Path::new("/var/folders/ab/T/.tmpX/repo"), "<WORKSPACE>"),
    );
    let pieces = [
        "Created", " (/", "var", "/f", "olders", "/ab", "/T", "/.", "tmpX", "/repo", "/", "hello",
        ".txt", ")",
    ];
    let lines: Vec<String> = pieces.iter().map(|p| delta("m1", p)).collect();
    let out = pushed(&mut r, &lines);
    assert_eq!(
        texts(&out),
        ["Created", " (<WORKSPACE>", "/", "hello", ".txt", ")"]
    );
    assert!(out.iter().all(|l| !l.contains("/var/folders")));
    // The joined line keeps the shape of the first piece.
    assert!(out[1].starts_with(r#"{"method":"item/agentMessage/delta","params":{"#));
}

#[test]
fn held_pieces_that_never_complete_a_path_come_out_unchanged_and_in_order() {
    let mut r = redactor();
    let lines = vec![
        delta("m1", "see /wo"),
        delta("m1", "rk/other"),
        r#"{"method":"turn/completed"}"#.to_owned(),
        delta("m2", "/home/some"),
    ];
    let out = pushed(&mut r, &lines);
    assert_eq!(
        texts(&out),
        ["see /wo", "rk/other", "<other>", "/home/some"]
    );
}

#[test]
fn a_path_split_between_two_streams_is_not_joined() {
    let mut r = redactor();
    let lines = vec![delta("m1", "/work/sp"), delta("m2", "ace/repo")];
    let out = pushed(&mut r, &lines);
    assert_eq!(texts(&out), ["/work/sp", "ace/repo"]);
}
