#!/usr/bin/env python3
"""Replays a recorded session of `claude` or `codex app-server` (tests/fixtures/acp) as the
CLI an agent drives. The recording is a list of lines the board wrote ("in") and lines the
CLI printed ("out"). This script prints, for the k-th line it reads from the agent, the
"out" lines that followed the k-th "in" line of the recording, so it does not matter what
the agent wrote, only how many lines it wrote and when.

With REPLAY_ASK=1 (Claude only) the replay also does what the real CLI does once approvals
are routed to a client: where the recording shows a tool call that the CLI refused
(`permission_denied`), it prints a permission request for that call right after the call
starts and waits for the answer before it goes on. The recording stays as it was; only the
request is added. A call the CLI ran without asking is not asked about.

REPLAY_FIXTURE is the recording, REPLAY_FLAVOR is `claude` or `codex`.
"""
import json
import os
import sys

fixture = os.environ["REPLAY_FIXTURE"]
flavor = os.environ["REPLAY_FLAVOR"]
ask_mode = os.environ.get("REPLAY_ASK") == "1"
resume_args = sys.argv[1:]

groups = [[]]
for raw in open(fixture):
    entry = json.loads(raw)
    if entry["dir"] == "in":
        groups.append([])
    else:
        groups[-1].append(entry["line"])

asks = [0]


def out(line):
    sys.stdout.write(line + "\n")
    sys.stdout.flush()


def refused_ids():
    ids = set()
    for group in groups:
        for line in group:
            message = json.loads(line)
            if message.get("subtype") == "permission_denied":
                ids.add(message["tool_use_id"])
    return ids


refused = refused_ids() if ask_mode and flavor == "claude" else set()


def wait_for_answer(is_answer):
    for raw in sys.stdin:
        if is_answer(json.loads(raw)):
            return
    sys.exit(0)


def maybe_ask(line):
    message = json.loads(line)
    if message.get("type") != "assistant":
        return
    for tool in [b for b in message["message"].get("content", []) if b.get("type") == "tool_use"]:
        if tool["id"] not in refused:
            continue
        asks[0] += 1
        ident = "ask-%d" % asks[0]
        out(json.dumps({"type": "control_request", "request_id": ident, "request": {
            "subtype": "can_use_tool", "tool_name": tool["name"], "input": tool["input"],
            "tool_use_id": tool["id"]}}))
        wait_for_answer(lambda m: m.get("type") == "control_response"
                        and m["response"]["request_id"] == ident)


def emit(lines):
    for line in lines:
        out(line)
        maybe_ask(line)


emit(groups[0])
step = 0
for raw in sys.stdin:
    step += 1
    if step < len(groups):
        emit(groups[step])
