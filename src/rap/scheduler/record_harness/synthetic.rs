//! The usage-limit fixtures, which a real account cannot produce on demand.

use std::path::PathBuf;

/// The usage-limit fixtures: the start of the recorded `simple-edit` session (the handshake
/// and the opening of the turn), then the documented error shape, which is not recorded from a
/// real account.
#[test]
#[ignore = "writes synthetic fixtures; see the module documentation"]
fn record_synthetic() {
    let out = PathBuf::from(
        std::env::var_os(crate::env_name!("RECORD_PROVIDER_IO"))
            .expect("set AGBOARD_RECORD_PROVIDER_IO"),
    );
    let reset = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":0,"rateLimitType":"five_hour"},"uuid":"<ID-1>","session_id":"<SESSION-1>"}"#;
    let result = r#"{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit","session_id":"<SESSION-1>"}"#;
    let codex_error = r#"{"method":"error","params":{"threadId":"<SESSION-1>","turnId":"<ID-2>","willRetry":false,"error":{"message":"You've hit your usage limit. Try again later.","codexErrorInfo":"usageLimitExceeded"}}}"#;
    let codex_done = r#"{"method":"turn/completed","params":{"threadId":"<SESSION-1>","turn":{"id":"<ID-2>","items":[],"status":"failed","error":{"message":"You've hit your usage limit. Try again later.","codexErrorInfo":"usageLimitExceeded"}}}}"#;
    for (provider, tail) in [
        ("claude", vec![reset, result]),
        ("codex", vec![codex_error, codex_done]),
    ] {
        let source = std::fs::read_to_string(out.join(format!("{provider}-simple-edit.jsonl")))
            .expect("record simple-edit first");
        let mut kept: Vec<String> = Vec::new();
        for line in source.lines() {
            let record: serde_json::Value = serde_json::from_str(line).unwrap();
            let text = record["line"].as_str().unwrap_or_default();
            // Keep the handshake: everything before the first model output of the turn.
            let model_output = text.contains("\"type\":\"assistant\"") || text.contains("\"item/");
            if model_output {
                break;
            }
            kept.push(line.to_owned());
        }
        for line in tail {
            kept.push(serde_json::json!({"dir": "out", "line": line}).to_string());
        }
        let path = out.join(format!("{provider}-usage-limit.jsonl"));
        std::fs::write(path, kept.join("\n") + "\n").unwrap();
    }
}
