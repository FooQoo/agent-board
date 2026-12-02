//! The Codex translator's control paths: resume, modes, approvals, cancel.

use serde_json::{Value, json};

use super::items::script_of;
use super::tests::open;
use super::*;

#[test]
fn a_session_is_resumed_with_its_thread_id() {
    let mut codex = Codex::default();
    codex.start(&open(Some("<SESSION-1>"), "acceptEdits"));
    let reply = json!({"id": 1, "result": {}});
    let step = codex.on_line(&reply);
    let resume: Value = serde_json::from_str(&step.write[1]).unwrap();
    assert_eq!(resume["method"], "thread/resume");
    assert_eq!(resume["params"]["threadId"], "<SESSION-1>");
    let opened = json!({"id": 2, "result": {"thread": {"id": "<SESSION-1>"}}});
    assert_eq!(
        codex.on_line(&opened).events,
        [Event::Opened("<SESSION-1>".into())]
    );
    let missing = json!({"id": 3, "error": {"message": "no rollout found"}});
    codex.pending.insert(3, Pending::Thread);
    assert_eq!(
        codex.on_line(&missing).events,
        [Event::OpenFailed("no rollout found".into())]
    );
}

#[test]
fn a_planning_session_is_read_only_and_set_mode_changes_the_next_turn() {
    let mut codex = Codex::default();
    codex.start(&open(None, "plan"));
    let step = codex.on_line(&json!({"id": 1, "result": {}}));
    let thread: Value = serde_json::from_str(&step.write[1]).unwrap();
    assert_eq!(thread["params"]["sandbox"], "read-only");
    codex.on_line(&json!({"id": 2, "result": {"thread": {"id": "t"}}}));
    let turn: Value = serde_json::from_str(&codex.prompt("x")[0]).unwrap();
    // No override on the turn: it would drop the thread's network and writable roots.
    assert!(turn["params"].get("sandboxPolicy").is_none(), "{turn}");
    codex.set_mode("acceptEdits").unwrap();
    let turn: Value = serde_json::from_str(&codex.prompt("x")[0]).unwrap();
    assert_eq!(turn["params"]["sandboxPolicy"]["type"], "workspaceWrite");
    assert!(codex.set_mode("yolo").is_err());
}

#[test]
fn approval_requests_are_forwarded_and_answered_as_the_client_decided() {
    let mut codex = Codex::default();
    codex.start(&open(None, "acceptEdits"));
    let command = json!({"jsonrpc": "2.0", "id": 90, "method": "item/commandExecution/requestApproval",
        "params": {"itemId": "i1", "command": "/bin/zsh -lc 'cargo test'", "cwd": "/w",
                   "commandActions": [{"type": "unknown", "command": "cargo test"}]}});
    let step = codex.on_line(&command);
    let [Event::Ask(ask)] = &step.events[..] else {
        panic!("{:?}", step.events);
    };
    assert_eq!(ask.tool_call["kind"], "execute");
    assert_eq!(ask.tool_call["toolCallId"], "i1");
    assert_eq!(
        ask.tool_call["rawInput"]["command"],
        json!(["bash", "-lc", "cargo test"])
    );
    let lines = codex.answer(&ask.id, true, None);
    let reply: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        (reply["id"].clone(), reply["result"]["decision"].clone()),
        (json!(90), json!("accept"))
    );

    let edit = json!({"jsonrpc": "2.0", "id": "x", "method": "item/fileChange/requestApproval",
        "params": {"itemId": "i2", "grantRoot": "/etc", "reason": "write outside"}});
    let step = codex.on_line(&edit);
    let [Event::Ask(ask)] = &step.events[..] else {
        panic!("{:?}", step.events);
    };
    assert_eq!(ask.tool_call["kind"], "edit");
    assert_eq!(ask.tool_call["rawInput"]["grantRoot"], "/etc");
    // A denial is `decline`, which lets the turn go on, not `cancel`, which ends it.
    let reply: Value =
        serde_json::from_str(&codex.answer(&ask.id, false, Some("not allowed"))[0]).unwrap();
    assert_eq!(
        (reply["id"].clone(), reply["result"]["decision"].clone()),
        (json!("x"), json!("decline"))
    );
    // An answer for a request that is gone writes nothing.
    assert!(codex.answer(&ask.id, true, None).is_empty());

    // A request for more permissions is answered with nothing granted.
    let more = json!({"jsonrpc": "2.0", "id": 4, "method": "item/permissions/requestApproval", "params": {}});
    let granted: Value = serde_json::from_str(&codex.on_line(&more).write[0]).unwrap();
    assert_eq!(granted["result"]["permissions"], json!({}));
    assert_eq!(granted["id"], 4);

    // A request this agent does not take part in is refused, not left waiting.
    let other =
        json!({"jsonrpc": "2.0", "id": 5, "method": "item/tool/requestUserInput", "params": {}});
    let refused: Value = serde_json::from_str(&codex.on_line(&other).write[0]).unwrap();
    assert_eq!(refused["error"]["code"], -32601);
}

#[test]
fn a_cancel_refuses_what_waits_for_a_decision_and_interrupts_once_the_turn_has_an_id() {
    let mut codex = Codex::default();
    codex.start(&open(None, "acceptEdits"));
    codex.on_line(&json!({"id": 1, "result": {}}));
    codex.on_line(&json!({"id": 2, "result": {"thread": {"id": "t"}}}));
    codex.prompt("go");
    // Cancelled before the turn has an id: nothing to write yet.
    assert!(codex.cancel().is_empty());
    let step = codex.on_line(&json!({"method": "turn/started", "params": {"turn": {"id": "u"}}}));
    let interrupt: Value = serde_json::from_str(&step.write[0]).unwrap();
    assert_eq!(interrupt["method"], "turn/interrupt");
    assert_eq!(interrupt["params"], json!({"threadId": "t", "turnId": "u"}));
    let ask = json!({"jsonrpc": "2.0", "id": 7, "method": "item/commandExecution/requestApproval", "params": {"itemId": "i"}});
    codex.on_line(&ask);
    let lines = codex.cancel();
    let reply: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(reply["result"]["decision"], "cancel");
    assert_eq!(lines.len(), 2);
}

#[test]
fn a_shell_wrapper_is_unwrapped_to_its_script() {
    assert_eq!(script_of("/bin/zsh -lc 'git status'"), "git status");
    assert_eq!(
        script_of("bash -lc \"cargo test --all\""),
        "cargo test --all"
    );
    assert_eq!(script_of("cargo test"), "cargo test");
    assert_eq!(script_of("sh -c ls"), "ls");
}
