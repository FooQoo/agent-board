//! The Claude translator against the lines a real `claude` printed (the recorded sessions
//! under `tests/fixtures/acp/claude`), and the permission requests, which the recordings do
//! not hold because the board's own driver runs Claude with an allow-list instead.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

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
        .join("tests/fixtures/acp/claude")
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

fn started(mode: &str) -> Claude {
    Claude {
        session: "S".into(),
        planning: mode == "plan",
        mode: mode.into(),
        ..Claude::default()
    }
}

/// The events of the CLI's lines of a recording, from the first up to (not including) the
/// first line of ours that `stop` accepts. The prompt is sent first, as the client would.
fn replay(claude: &mut Claude, name: &str, stop: impl Fn(&Value) -> bool) -> Vec<Event> {
    claude.prompt("go");
    let mut events = Vec::new();
    for (from_cli, line) in recorded(name).into_iter().skip(1) {
        if !from_cli && stop(&line) {
            break;
        }
        if from_cli {
            events.extend(claude.on_line(&line).events);
        }
    }
    events
}

fn updates(events: &[Event]) -> Vec<&Value> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Update(u) => Some(u),
            _ => None,
        })
        .collect()
}

#[test]
fn a_recorded_command_is_a_tool_call_with_its_result_and_the_turn_ends() {
    let mut claude = started("acceptEdits");
    let events = replay(&mut claude, "allowed-command", |_| false);
    let updates = updates(&events);
    let call = updates
        .iter()
        .find(|u| u["sessionUpdate"] == "tool_call")
        .unwrap();
    assert_eq!(call["kind"], "execute");
    assert!(call["title"].as_str().unwrap().starts_with("git status"));
    assert_eq!(call["_meta"]["claudeCode"]["toolName"], "Bash");
    let done = updates
        .iter()
        .find(|u| u["sessionUpdate"] == "tool_call_update")
        .unwrap();
    assert_eq!(done["toolCallId"], call["toolCallId"]);
    assert_eq!(done["status"], "completed");
    assert_eq!(
        events.last(),
        Some(&Event::TurnEnd(TurnEnd::Stopped("end_turn")))
    );

    // A tool that failed is a failed update, and the turn still ends normally.
    let mut claude = started("acceptEdits");
    let events = replay(&mut claude, "denied-command", |_| false);
    let failed = updates_of(&events, "tool_call_update");
    assert_eq!(failed[0]["status"], "failed");
    assert_eq!(
        events.last(),
        Some(&Event::TurnEnd(TurnEnd::Stopped("end_turn")))
    );
}

fn updates_of<'a>(events: &'a [Event], kind: &str) -> Vec<&'a Value> {
    updates(events)
        .into_iter()
        .filter(|u| u["sessionUpdate"] == kind)
        .collect()
}

#[test]
fn a_recorded_usage_limit_is_a_rate_limit_failure() {
    let mut claude = started("acceptEdits");
    let events = replay(&mut claude, "usage-limit", |_| false);
    let Some(Event::TurnEnd(TurnEnd::Failed(failure))) = events.last() else {
        panic!("{:?}", events.last());
    };
    assert!(failure.rate_limit);
    assert!(failure.message.contains("hit your limit"));
}

#[test]
fn a_cancel_and_a_note_are_the_lines_the_board_sent_in_the_recordings() {
    let sent = |name: &str, kind: &str| {
        recorded(name)
            .into_iter()
            .find(|(from_cli, l)| !from_cli && l["type"] == kind)
            .map(|(_, l)| l)
            .unwrap()
    };
    let mut claude = started("acceptEdits");
    replay(&mut claude, "cancel-mid-turn", |l| {
        l["type"] == "control_request"
    });
    let lines = claude.cancel();
    let ours: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        ours["request"],
        sent("cancel-mid-turn", "control_request")["request"]
    );
    // The turn that was interrupted ends as cancelled when its result comes.
    let end = recorded("cancel-mid-turn")
        .into_iter()
        .map(|(_, l)| l)
        .find(|l| l["type"] == "result")
        .unwrap();
    assert_eq!(
        claude.on_line(&end).events,
        [Event::TurnEnd(TurnEnd::Stopped("cancelled"))]
    );

    let mut claude = started("acceptEdits");
    replay(&mut claude, "note-mid-turn", |l| l["type"] == "user");
    let (id, lines) = claude
        .steer("Also create extra.txt holding the line: NOTE")
        .unwrap();
    assert_eq!(id, 0);
    let note = recorded("note-mid-turn")
        .into_iter()
        .filter(|(from_cli, _)| !from_cli)
        .nth(1)
        .unwrap()
        .1;
    assert_eq!(serde_json::from_str::<Value>(&lines[0]).unwrap(), note);
    // With no turn running there is nothing to steer.
    assert!(started("acceptEdits").steer("x").is_none());
}

#[test]
fn a_permission_request_is_forwarded_and_the_decision_is_the_answer() {
    let mut claude = started("acceptEdits");
    claude.prompt("go");
    let request = json!({"type": "control_request", "request_id": "r1", "request": {
        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "tu",
        "input": {"command": "cargo test", "description": "x"}}});
    let [Event::Ask(ask)] = &claude.on_line(&request).events[..] else {
        panic!("a request to forward");
    };
    assert_eq!(ask.id, "r1");
    assert_eq!(ask.tool_call["kind"], "execute");
    assert_eq!(ask.tool_call["toolCallId"], "tu");
    assert_eq!(ask.tool_call["rawInput"]["command"], "cargo test");
    assert_eq!(ask.tool_call["_meta"]["claudeCode"]["toolName"], "Bash");
    let allow: Value = serde_json::from_str(&claude.answer("r1", true, None)[0]).unwrap();
    assert_eq!(allow["response"]["request_id"], "r1");
    assert_eq!(allow["response"]["response"]["behavior"], "allow");
    assert_eq!(
        allow["response"]["response"]["updatedInput"]["command"],
        "cargo test"
    );
    // Answered once: a second answer, or one for another request, writes nothing.
    assert!(claude.answer("r1", true, None).is_empty());

    let other = json!({"type": "control_request", "request_id": "r2", "request": {
        "subtype": "can_use_tool", "tool_name": "WebFetch", "tool_use_id": "t2", "input": {}}});
    claude.on_line(&other);
    let deny: Value = serde_json::from_str(&claude.answer("r2", false, None)[0]).unwrap();
    assert_eq!(deny["response"]["response"]["behavior"], "deny");
    assert_eq!(
        deny["response"]["response"]["message"],
        "The board's policy does not allow this tool."
    );
}

#[test]
fn a_denial_tells_claude_the_reason_and_lets_the_turn_go_on() {
    let mut claude = started("acceptEdits");
    claude.prompt("go");
    let request = json!({"type": "control_request", "request_id": "r1", "request": {
        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "tu",
        "input": {"command": "node build.js"}}});
    claude.on_line(&request);
    let reason = "This was not allowed: `node build.js` (it is not one of the allowed commands).";
    let deny: Value = serde_json::from_str(&claude.answer("r1", false, Some(reason))[0]).unwrap();
    let body = &deny["response"]["response"];
    assert_eq!(body["behavior"], "deny");
    assert_eq!(body["message"], reason);
    // The denial ends this tool call only: the turn is not interrupted.
    assert_eq!(body["interrupt"], false);
    // The turn goes on: a later request in the same turn is still forwarded and answered.
    let next = json!({"type": "control_request", "request_id": "r2", "request": {
        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "tu2",
        "input": {"command": "cargo test"}}});
    assert!(matches!(&claude.on_line(&next).events[..], [Event::Ask(_)]));
    let allow: Value = serde_json::from_str(&claude.answer("r2", true, None)[0]).unwrap();
    assert_eq!(allow["response"]["response"]["behavior"], "allow");
}

#[test]
fn a_cancel_refuses_what_waits_and_only_a_running_turn_is_interrupted() {
    let mut claude = started("acceptEdits");
    assert!(claude.cancel().is_empty());
    claude.prompt("go");
    let request = json!({"type": "control_request", "request_id": "r1", "request": {
        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "tu", "input": {"command": "ls"}}});
    claude.on_line(&request);
    let lines = claude.cancel();
    assert_eq!(lines.len(), 2);
    let deny: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(deny["response"]["response"]["behavior"], "deny");
    let interrupt: Value = serde_json::from_str(&lines[1]).unwrap();
    assert_eq!(interrupt["request"]["subtype"], "interrupt");
}

#[test]
fn the_launch_follows_the_phase_and_the_saved_session() {
    let (execution, _) = prepare(&open(None, "acceptEdits")).unwrap();
    let args = execution.args;
    let at = |flag: &str| args.iter().position(|a| a == flag).unwrap();
    assert_eq!(args[at("--permission-prompt-tool") + 1], "stdio");
    assert_eq!(args[at("--permission-mode") + 1], "acceptEdits");
    assert_eq!(args[at("--session-id") + 1].len(), 36);
    // The board's policy (sandbox settings, or the allow-list) comes before the mode flag.
    assert!(args.iter().any(|a| a == "--settings"));
    assert!(at("--settings") < at("--permission-mode"));
    assert!(!args.iter().any(|a| a.contains("dangerously")));

    let (planning, _) = prepare(&open(Some("abc"), "plan")).unwrap();
    assert!(planning.args.iter().any(|a| a == "--resume"));
    assert!(
        !planning
            .args
            .iter()
            .any(|a| a == "--session-id" || a == "--settings")
    );
    assert_eq!(planning.args.last().map(String::as_str), Some("plan"));
}

#[test]
fn set_mode_changes_a_running_session_but_a_planning_one_stays_in_plan() {
    let mut claude = started("acceptEdits");
    let line: Value = serde_json::from_str(&claude.set_mode("plan").unwrap()[0]).unwrap();
    assert_eq!(
        line["request"],
        json!({"subtype": "set_permission_mode", "mode": "plan"})
    );
    assert!(claude.set_mode("plan").unwrap().is_empty());
    assert!(claude.set_mode("yolo").is_err());
    let mut planning = started("plan");
    assert!(planning.set_mode("acceptEdits").is_err());
}

#[test]
fn the_background_tasks_of_the_cli_are_noted_for_the_board() {
    let mut claude = started("acceptEdits");
    let step = claude.on_line(&json!({
        "type": "system",
        "subtype": "background_tasks_changed",
        "tasks": [{"id": "a"}, {"id": "b"}],
    }));
    let [Event::Update(update)] = step.events.as_slice() else {
        panic!("one update: {:?}", step.events);
    };
    assert_eq!(update["_meta"]["board"]["backgroundTasks"], 2);
    assert_eq!(update["sessionUpdate"], "agent_thought_chunk");
    let step = claude.on_line(&json!({
        "type": "system",
        "subtype": "background_tasks_changed",
        "tasks": [],
    }));
    let [Event::Update(update)] = step.events.as_slice() else {
        panic!("one update: {:?}", step.events);
    };
    assert_eq!(update["_meta"]["board"]["backgroundTasks"], 0);
}
