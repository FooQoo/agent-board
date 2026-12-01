//! A subagent's thread must not be mistaken for the session's own. The ids are from a real
//! app-server log (the ones the hand-written driver's test uses): the parent's turn, then a
//! subagent's turn on a thread of its own, whose `rootTurnId` is the parent's turn.

use serde_json::{Value, json};

use super::tests::open;
use super::*;

const PARENT_THREAD: &str = "01a22f10-a217-7451-9639-c14a2f8f06f1";
const PARENT_TURN: &str = "01a22f10-a44c-7230-a61e-8ba366e8c016";
const CHILD_THREAD: &str = "01a22f10-e45c-7a80-872e-aa5e4cded7b9";
const CHILD_TURN: &str = "01a22f10-e4a1-7003-9be1-0416cabde683";

fn turn_line(method: &str, thread: &str, turn: &str) -> Value {
    json!({"method": method, "params": {"threadId": thread, "turn": {
        "id": turn, "rootTurnId": PARENT_TURN, "items": [], "status": "inProgress", "error": null}}})
}

fn message_line(thread: &str, turn: &str, text: &str) -> Value {
    json!({"method": "item/completed", "params": {"threadId": thread, "turnId": turn,
        "item": {"type": "agentMessage", "id": "m", "text": text}}})
}

/// A translator whose thread is open and whose turn has started.
fn running_parent_turn() -> Codex {
    let mut codex = Codex::default();
    codex.start(&open(None, "acceptEdits"));
    codex.on_line(&json!({"id": 1, "result": {}}));
    codex.on_line(&json!({"id": 2, "result": {"thread": {"id": PARENT_THREAD}}}));
    codex.prompt("go");
    let started = codex.on_line(&turn_line("turn/started", PARENT_THREAD, PARENT_TURN));
    assert!(started.events.is_empty());
    assert_eq!(codex.turn.as_deref(), Some(PARENT_TURN));
    codex
}

#[test]
fn a_subagents_turn_does_not_replace_or_end_the_parents_turn() {
    let mut codex = running_parent_turn();
    // The subagent's turn starts: the parent's turn stays the turn to interrupt.
    codex.on_line(&turn_line("turn/started", CHILD_THREAD, CHILD_TURN));
    assert_eq!(codex.turn.as_deref(), Some(PARENT_TURN));
    // What the subagent says and ends with is not the session's.
    let said = codex.on_line(&message_line(CHILD_THREAD, CHILD_TURN, "child note"));
    assert!(said.events.is_empty(), "{:?}", said.events);
    let child_done = codex.on_line(&turn_line("turn/completed", CHILD_THREAD, CHILD_TURN));
    assert!(child_done.events.is_empty(), "{:?}", child_done.events);
    assert_eq!(codex.turn.as_deref(), Some(PARENT_TURN));
    // A cancel still interrupts the parent's turn.
    let interrupt: Value = serde_json::from_str(&codex.cancel()[0]).unwrap();
    assert_eq!(
        interrupt["params"],
        json!({"threadId": PARENT_THREAD, "turnId": PARENT_TURN})
    );
    // The parent's own events still count, and its turn ends the prompt.
    let said = codex.on_line(&message_line(PARENT_THREAD, PARENT_TURN, "done"));
    assert_eq!(said.events.len(), 1);
    let ended = codex.on_line(&turn_line("turn/completed", PARENT_THREAD, PARENT_TURN));
    assert!(matches!(&ended.events[..], [Event::TurnEnd(_)]));
    assert_eq!(codex.turn, None);
}

#[test]
fn a_turn_that_is_not_its_own_root_is_a_subagents_whatever_the_thread_says() {
    let mut codex = running_parent_turn();
    let ended = codex.on_line(&turn_line("turn/completed", PARENT_THREAD, CHILD_TURN));
    assert!(ended.events.is_empty());
    assert_eq!(codex.turn.as_deref(), Some(PARENT_TURN));
}

#[test]
fn a_subagents_approval_request_is_still_forwarded() {
    // The subagent's command waits for an answer like any other, or it would hold the turn.
    let mut codex = running_parent_turn();
    let ask = json!({"jsonrpc": "2.0", "id": 9, "method": "item/commandExecution/requestApproval",
        "params": {"threadId": CHILD_THREAD, "itemId": "i", "command": "ls"}});
    assert!(matches!(&codex.on_line(&ask).events[..], [Event::Ask(_)]));
}
