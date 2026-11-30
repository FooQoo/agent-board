//! The Codex translator against the lines a real `codex app-server` printed (the recorded
//! sessions under `tests/fixtures/acp/codex`), plus the approval requests, which the
//! recordings do not hold because the board's own driver runs Codex with approvals off.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;

pub(super) fn open(resume: Option<&str>, mode: &str) -> Open {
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
        let first = codex.start(&open(None, mode)).write;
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
