#!/usr/bin/env python3
"""A fake `claude -p --input-format stream-json --output-format stream-json`: JSON lines on
stdio, in the shapes the real one printed (see tests/fixtures/acp/claude) and the
`can_use_tool` permission request that `--permission-prompt-tool stdio` adds. The message
picks what the turn does:

  run:<command>  a Bash tool call that asks for permission, then ends with the decision
  edit           a Write tool call that asks for permission, then ends with the decision
  hang           streams some text and waits to be interrupted
  ask            a tool call that stays running (a question waits for an answer) until the
                 next message arrives
  limit          the usage limit
  anything else  streams the text back and ends

FAKE_CLAUDE_TURN, when set, is the turn of every message, whatever its text says.

FAKE_CLAUDE_LOG, when set, receives the arguments (one JSON line) and every line it reads.
"""
import json
import os
import sys

LOG = os.environ.get("FAKE_CLAUDE_LOG")
args = sys.argv[1:]
session = "S1"
for flag in ("--session-id", "--resume"):
    if flag in args:
        session = args[args.index(flag) + 1]
state = {"waiting": None, "started": False, "tool": None}


def log(text):
    if LOG:
        with open(LOG, "a") as handle:
            handle.write(text + "\n")


def out(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


def assistant(*blocks):
    out({"type": "assistant", "message": {"role": "assistant", "content": list(blocks)}, "session_id": session})


def tool_result(tool_id, text, error=False):
    block = {"type": "tool_result", "tool_use_id": tool_id, "content": text, "is_error": error}
    out({"type": "user", "message": {"role": "user", "content": [block]}, "session_id": session})


def result(error=False, text="done"):
    line = {"type": "result", "subtype": "success", "is_error": error, "result": text, "session_id": session}
    if not error:
        # The process's totals, which grow with every turn, as the real CLI reports them.
        state["turns"] = state.get("turns", 0) + 1
        n = state["turns"]
        line["total_cost_usd"] = 0.01 * n
        line["modelUsage"] = {"claude-fake": {
            "inputTokens": 10 * n, "outputTokens": 5 * n, "cacheReadInputTokens": 100 * n,
            "cacheCreationInputTokens": 20 * n, "thinkingTokens": n, "costUSD": 0.01 * n,
            "contextWindow": 200000}}
    out(line)
    state["waiting"] = None


def ask_permission(name, tool_input):
    state["tool"] = ("tu1", name)
    assistant({"type": "tool_use", "id": "tu1", "name": name, "input": tool_input})
    out({"type": "control_request", "request_id": "cr1", "request": {
        "subtype": "can_use_tool", "tool_name": name, "input": tool_input, "tool_use_id": "tu1"}})
    state["waiting"] = "permission"


def turn(text):
    text = os.environ.get("FAKE_CLAUDE_TURN") or text
    if not state["started"]:
        state["started"] = True
        out({"type": "system", "subtype": "init", "session_id": session, "cwd": os.getcwd()})
    if text.startswith("run:"):
        ask_permission("Bash", {"command": text[4:]})
    elif text == "edit":
        ask_permission("Write", {"file_path": "a.txt", "content": "x"})
    elif text == "hang":
        assistant({"type": "text", "text": "working"})
        state["waiting"] = "interrupt"
    elif text == "ask":
        assistant({"type": "tool_use", "id": "tu2", "name": "Bash", "input": {"command": "agboard message ask"}})
        state["waiting"] = "answer"
    elif text == "limit":
        out({"type": "rate_limit_event", "rate_limit_info": {"status": "rejected", "resetsAt": 4000000000}})
        result(True, "You've hit your limit")
    else:
        assistant({"type": "text", "text": "echo: " + text})
        result()


log(json.dumps(args))
for raw in sys.stdin:
    log(raw.rstrip("\n"))
    message = json.loads(raw)
    kind = message.get("type")
    if kind == "user":
        text = message["message"]["content"]
        if state["waiting"] == "answer":
            tool_result("tu2", "answered: " + text)
            assistant({"type": "text", "text": "got: " + text})
            result()
        elif state["waiting"] == "interrupt":
            assistant({"type": "text", "text": "steered: " + text})
            result()
        else:
            turn(text)
    elif kind == "control_request":
        subtype = message["request"]["subtype"]
        out({"type": "control_response", "response": {
            "subtype": "success", "request_id": message["request_id"], "response": {}}})
        if subtype == "interrupt":
            result()
    elif kind == "control_response" and state["waiting"] == "permission":
        decision = message["response"]["response"]["behavior"]
        tool_id, name = state["tool"]
        tool_result(tool_id, "ok" if decision == "allow" else "denied", decision != "allow")
        assistant({"type": "text", "text": "decision: " + decision})
        result()
