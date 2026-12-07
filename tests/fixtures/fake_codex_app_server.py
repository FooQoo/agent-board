#!/usr/bin/env python3
"""A fake `codex app-server --listen stdio://`: JSON-RPC lines on stdio, in the shapes the real
one printed (see tests/fixtures/acp/codex). The prompt picks what the turn does:

  run:<command>  starts a command item, asks for approval, and finishes with the decision
  hang           streams some text and waits to be interrupted
  steerable      waits for turn/steer, then finishes
  limit          fails on the usage limit
  anything else  streams the text back and ends

FAKE_CODEX_TURN, when set, is the turn of every prompt, whatever its text says.

It writes every line it reads to the file named by FAKE_CODEX_LOG, when set, so a test can
check what the agent sent.
"""
import json
import os
import sys

LOG = os.environ.get("FAKE_CODEX_LOG")
state = {"waiting": None, "command": None, "thread": "T1"}


def out(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


def notify(method, params):
    out({"method": method, "params": params})


def finish(status="completed", error=None):
    if status == "completed":
        # The thread's totals, which grow with every turn, as the real app-server reports them.
        state["turns"] = state.get("turns", 0) + 1
        n = state["turns"]
        total = {"totalTokens": 130 * n, "inputTokens": 120 * n, "cachedInputTokens": 100 * n,
                 "cacheWriteInputTokens": 0, "outputTokens": 10 * n, "reasoningOutputTokens": n}
        notify("thread/tokenUsage/updated", {"threadId": state["thread"], "turnId": "U1", "tokenUsage": {
            "total": total, "last": total, "modelContextWindow": 200000}})
    turn = {"id": "U1", "items": [], "status": status, "error": error}
    notify("turn/completed", {"threadId": state["thread"], "turn": turn})
    state["waiting"] = None


def say(text):
    """A message the way Codex prints it: started, streamed, completed with its whole text."""
    state["messages"] = state.get("messages", 0) + 1
    item = {"type": "agentMessage", "id": "m%d" % state["messages"], "text": ""}
    notify("item/started", {"threadId": state["thread"], "turnId": "U1", "item": item})
    notify("item/agentMessage/delta", {"threadId": state["thread"], "turnId": "U1", "itemId": item["id"], "delta": text})
    item = dict(item, text=text)
    notify("item/completed", {"threadId": state["thread"], "turnId": "U1", "item": item})


def command_item(status, output=None, code=None):
    return {
        "type": "commandExecution", "id": "c1", "command": "/bin/sh -lc '%s'" % state["command"],
        "cwd": os.getcwd(), "status": status, "aggregatedOutput": output, "exitCode": code,
    }


def start_turn(text):
    text = os.environ.get("FAKE_CODEX_TURN") or text
    notify("turn/started", {"threadId": state["thread"], "turn": {"id": "U1", "status": "inProgress"}})
    if text.startswith("run:"):
        state["command"] = text[4:]
        notify("item/started", {"threadId": state["thread"], "turnId": "U1", "item": command_item("inProgress")})
        out({"jsonrpc": "2.0", "id": 900, "method": "item/commandExecution/requestApproval",
             "params": {"threadId": state["thread"], "turnId": "U1", "itemId": "c1", "cwd": os.getcwd(),
                        "command": "/bin/sh -lc '%s'" % state["command"]}})
        state["waiting"] = "approval"
    elif text == "hang":
        say("working")
        state["waiting"] = "interrupt"
    elif text == "steerable":
        say("working")
        state["waiting"] = "steer"
    elif text == "limit":
        finish("failed", {"message": "You've hit your usage limit.", "codexErrorInfo": "usageLimitExceeded"})
    else:
        say("echo: " + text)
        finish()


for raw in sys.stdin:
    if LOG:
        with open(LOG, "a") as log:
            log.write(raw)
    message = json.loads(raw)
    method, ident = message.get("method"), message.get("id")
    if method == "initialize":
        out({"id": ident, "result": {"userAgent": "fake-codex"}})
    elif method in ("thread/start", "thread/resume"):
        state["thread"] = message["params"].get("threadId", "T1")
        out({"id": ident, "result": {"thread": {"id": state["thread"]}}})
    elif method == "turn/start":
        out({"id": ident, "result": {"turn": {"id": "U1", "status": "inProgress"}}})
        start_turn(message["params"]["input"][0]["text"])
    elif method == "turn/steer":
        out({"id": ident, "result": {"turnId": "U1"}})
        say(" steered: " + message["params"]["input"][0]["text"])
        finish()
    elif method == "turn/interrupt":
        out({"id": ident, "result": {}})
        finish("interrupted")
    elif method is None and ident == 900:
        accepted = message["result"]["decision"] == "accept"
        if accepted:
            notify("item/completed", {"threadId": state["thread"], "turnId": "U1", "item": command_item("completed", "ran\n", 0)})
        else:
            notify("item/completed", {"threadId": state["thread"], "turnId": "U1", "item": command_item("declined")})
        say("decision: " + message["result"]["decision"])
        finish()
