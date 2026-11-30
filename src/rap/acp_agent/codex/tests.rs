//! The Codex translator against the lines a real `codex app-server` printed (the recorded
//! sessions under `tests/fixtures/acp/codex`), plus the approval requests, which the
//! recordings do not hold because the board's own driver runs Codex with approvals off.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::items::script_of;
use super::*;

fn open(resume: Option<&str>, mode: &str) -> Open {
    Open {
        cwd: PathBuf::from("/w"),
        resume: resume.map(str::to_owned),
        mode: mode.to_owned(),
    }
}

/// The recorded lines of a scenario: `(from the CLI, line)`.
fn recorded(name: &str) -> Vec<(bool, Value)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/acp/codex")
        .join(format!("{name}.jsonl"));
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| {
            let entry: Value = serde_json::from_str(line).unwrap();
            let text = entry["line"].as_str().unwrap();
            (entry["dir"] == "out", serde_json::from_str(text).unwrap())
        })
        .collect()
}

/// A translator that has been through `initialize` and `thread/start` of a recording.
struct Session {
    codex: Codex,
    events: Vec<Event>,
    written: Vec<Value>,
}

impl Session {
    fn new(mode: &str) -> Self {
        let mut codex = Codex::default();
        let first = codex.start(&open(None, mode));
        Self {
            codex,
            events: Vec::new(),
            written: first
                .iter()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect(),
        }
    }

    fn feed(&mut self, line: &Value) {
        let step = self.codex.on_line(line);
        self.written.extend(
            step.write
                .iter()
                .map(|l| serde_json::from_str::<Value>(l).unwrap()),
        );
        self.events.extend(step.events);
    }

    /// Feed the recording's output lines up to the first request of ours with `method`,
    /// starting the turn once the thread is open.
    fn replay_until(&mut self, name: &str, method: Option<&str>) {
        let mut prompted = false;
        for (from_cli, line) in recorded(name) {
            if !from_cli {
                if method.is_some_and(|m| line["method"] == m) {
                    return;
                }
                continue;
            }
            self.feed(&line);
            if !prompted && self.codex.thread.is_some() {
                prompted = true;
                let lines = self.codex.prompt("go");
                self.written.extend(
                    lines
                        .iter()
                        .map(|l| serde_json::from_str::<Value>(l).unwrap()),
                );
            }
        }
    }

    fn updates(&self) -> Vec<&Value> {
        self.events
            .iter()
            .filter_map(|e| match e {
                Event::Update(u) => Some(u),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_recorded_session_opens_runs_a_command_and_ends() {
    let mut session = Session::new("acceptEdits");
    session.replay_until("allowed-command", None);
    // The first lines are ours: initialize, then (after its reply) initialized and the thread.
    let methods: Vec<&str> = session
        .written
        .iter()
        .filter_map(|l| l["method"].as_str())
        .collect();
    assert_eq!(
        methods,
        ["initialize", "initialized", "thread/start", "turn/start"]
    );
    let thread = &session.written[2]["params"];
    assert_eq!(thread["sandbox"], "workspace-write");
    assert_eq!(thread["approvalPolicy"], "on-request");
    assert!(
        session
            .events
            .contains(&Event::Opened("<SESSION-1>".into()))
    );

    let updates = session.updates();
    let call = updates
        .iter()
        .find(|u| u["sessionUpdate"] == "tool_call")
        .unwrap();
    assert_eq!(call["kind"], "execute");
    assert_eq!(call["title"], "git status");
    assert_eq!(call["rawInput"]["command"], "/bin/zsh -lc 'git status'");
    let done = updates
        .iter()
        .find(|u| u["sessionUpdate"] == "tool_call_update")
        .unwrap();
    assert_eq!(done["status"], "completed");
    assert!(
        done["rawOutput"]["output"]
            .as_str()
            .unwrap()
            .contains("working tree clean")
    );
    let text: String = updates
        .iter()
        .filter(|u| u["sessionUpdate"] == "agent_message_chunk")
        .filter_map(|u| u["content"]["text"].as_str())
        .collect();
    assert!(text.contains("The current branch is `main`."), "{text}");
    assert_eq!(
        session.events.last(),
        Some(&Event::TurnEnd(TurnEnd::Stopped("end_turn")))
    );
}

#[test]
fn a_cancel_and_a_steer_are_the_lines_the_board_sent_in_the_recordings() {
    let mut session = Session::new("acceptEdits");
    session.replay_until("cancel-mid-turn", Some("turn/interrupt"));
    let lines = session.codex.cancel();
    let recorded_line = recorded("cancel-mid-turn")
        .into_iter()
        .find(|(from_cli, l)| !from_cli && l["method"] == "turn/interrupt")
        .unwrap()
        .1;
    assert_eq!(
        serde_json::from_str::<Value>(&lines[0]).unwrap(),
        recorded_line
    );

    let mut session = Session::new("acceptEdits");
    session.replay_until("note-mid-turn", Some("turn/steer"));
    let (id, lines) = session
        .codex
        .steer("Also create extra.txt holding the line: NOTE")
        .unwrap();
    let recorded_line = recorded("note-mid-turn")
        .into_iter()
        .find(|(from_cli, l)| !from_cli && l["method"] == "turn/steer")
        .unwrap()
        .1;
    assert_eq!(
        serde_json::from_str::<Value>(&lines[0]).unwrap(),
        recorded_line
    );
    // The recorded reply to it says the steer was taken.
    let reply = json!({"id": id, "result": {"turnId": "<ID-2>"}});
    assert_eq!(
        session.codex.on_line(&reply).events,
        [Event::SteerDone { id, ok: true }]
    );
}

#[test]
fn an_interrupted_turn_is_cancelled_and_a_usage_limit_carries_its_reset() {
    let mut session = Session::new("acceptEdits");
    session.replay_until("cancel-mid-turn", None);
    assert_eq!(
        session.events.last(),
        Some(&Event::TurnEnd(TurnEnd::Stopped("cancelled")))
    );

    let mut session = Session::new("acceptEdits");
    let limits = json!({"method": "account/rateLimits/updated", "params": {"rateLimits": {
        "primary": {"usedPercent": 100, "resetsAt": 4_000_000_000_i64},
        "secondary": {"usedPercent": 10, "resetsAt": 4_100_000_000_i64},
    }}});
    session.replay_until("usage-limit", None);
    session.feed(&limits);
    let failed = json!({"method": "turn/completed", "params": {"turn": {
        "id": "<ID-2>", "status": "failed",
        "error": {"message": "You've hit your usage limit.", "codexErrorInfo": "usageLimitExceeded"},
    }}});
    // The recording already ended the turn; a second thread starts a fresh one.
    session.codex.turn = Some("<ID-2>".into());
    session.feed(&failed);
    let Some(Event::TurnEnd(TurnEnd::Failed(failure))) = session.events.last() else {
        panic!("{:?}", session.events.last());
    };
    assert!(failure.rate_limit);
    assert_eq!(failure.resets_at, Some(4_000_000_000));
}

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
    assert_eq!(turn["params"]["sandboxPolicy"], json!({"type": "readOnly"}));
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
    let lines = codex.answer(&ask.id, true);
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
    let reply: Value = serde_json::from_str(&codex.answer(&ask.id, false)[0]).unwrap();
    assert_eq!(
        (reply["id"].clone(), reply["result"]["decision"].clone()),
        (json!("x"), json!("decline"))
    );
    // An answer for a request that is gone writes nothing.
    assert!(codex.answer(&ask.id, true).is_empty());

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
