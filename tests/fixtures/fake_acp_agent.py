#!/usr/bin/env python3
"""A scripted stand-in for an ACP adapter (an ACP adapter), for tests.

It speaks JSON-RPC over stdio the way the adapters do and records what it receives:
FAKE_ACP_OUT is a directory that gets args-N.txt, env-N.txt, rpc-N.log (every line received,
one start per N), answers-N.log (the replies the client gave to our permission requests), a
started-N file when the first turn begins and closed-N when stdin closes.

FAKE_ACP_MODE picks the script:
  steer  (default) the first prompt waits until it is steered or cancelled
  quick  every prompt ends at once
  perm   the first prompt asks permission for each command in FAKE_ACP_COMMANDS (separated by
         newlines), logs the answers, then ends
  turns  prompt N asks permission for line N of FAKE_ACP_COMMANDS, logs the answer, then ends
  limit  the first prompt fails with a usage-limit error
  slow   the first prompt ends by itself after FAKE_ACP_SLOW seconds (default 3)
  auth   session/new, session/resume and session/load fail with -32000 (authentication required)
FAKE_ACP_LIMIT=plain makes `limit` send a quota error with a kind and a wait.
FAKE_ACP_STEERING=0 leaves out the steering extension.
FAKE_ACP_INFO is a JSON object sent as `agentInfo` of the initialize reply (none when unset).
FAKE_ACP_INIT=error answers initialize with an error; =silent never answers it.
FAKE_ACP_RESUME=0 leaves out `session/resume`; FAKE_ACP_LOAD=1 advertises `session/load`.
FAKE_ACP_AUTH_METHODS is a JSON list sent as `authMethods`.
"""
import json
import os
import sys
import threading
import time

OUT = os.environ["FAKE_ACP_OUT"]
MODE = os.environ.get("FAKE_ACP_MODE", "steer")
STEERING = os.environ.get("FAKE_ACP_STEERING", "1") != "0"
INIT = os.environ.get("FAKE_ACP_INIT", "")
CAN_RESUME = os.environ.get("FAKE_ACP_RESUME", "1") != "0"
CAN_LOAD = os.environ.get("FAKE_ACP_LOAD", "0") == "1"

n = 1
while os.path.exists(os.path.join(OUT, "rpc-%d.log" % n)):
    n += 1
with open(os.path.join(OUT, "args-%d.txt" % n), "w") as f:
    f.write("\n".join(sys.argv[1:]))
with open(os.path.join(OUT, "env-%d.txt" % n), "w") as f:
    for key in ("INITIAL_AGENT_MODE",):
        f.write("%s=%s\n" % (key, os.environ.get(key, "")))
rpc_log = open(os.path.join(OUT, "rpc-%d.log" % n), "a", buffering=1)
answers = open(os.path.join(OUT, "answers-%d.log" % n), "a", buffering=1)

write_lock = threading.Lock()
state = {"prompts": 0, "release": None, "pending_prompt": None}
waiting = {}
cv = threading.Condition()


def send(obj):
    with write_lock:
        sys.stdout.write(json.dumps(obj) + "\n")
        sys.stdout.flush()


def reply(rid, result):
    send({"jsonrpc": "2.0", "id": rid, "result": result})


def update(text):
    send(
        {
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {
                "sessionId": "acp-sess-1",
                "update": {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": text},
                },
            },
        }
    )


def ask_permission(command):
    rid = "perm-%d" % (len(waiting) + 1)
    event = threading.Event()
    waiting[rid] = [event, None]
    send(
        {
            "jsonrpc": "2.0",
            "id": rid,
            "method": "session/request_permission",
            "params": {
                "sessionId": "acp-sess-1",
                # The shape an ACP adapter for Claude sends: the tool's name is a top-level
                # field of the tool call (there is no `_meta.claudeCode`), and the options
                # carry their own ids and kinds.
                "toolCall": {
                    "toolCallId": "tc-" + rid,
                    "name": "Bash",
                    "status": "pending",
                    "title": command,
                    "kind": "execute",
                    "rawInput": {"command": command, "description": "Run it"},
                    "content": [
                        {"type": "content", "content": {"type": "text", "text": "Run it"}}
                    ],
                    "locations": [],
                },
                "options": [
                    {"optionId": "allow-once", "name": "Yes", "kind": "allow_once"},
                    {
                        "optionId": "allow-with-updates",
                        "name": "Yes, and allow access to commands",
                        "kind": "allow_always",
                    },
                    {"optionId": "reject", "name": "No", "kind": "reject_once"},
                ],
            },
        }
    )
    event.wait(20)
    result = waiting[rid][1] or {}
    outcome = result.get("outcome") or {}
    line = command + " => " + json.dumps(outcome)
    denied = (result.get("_meta") or {}).get("board", {}).get("denied")
    if denied:
        line += " told: " + json.dumps(denied)
    answers.write(line + "\n")


def run_prompt(rid, text):
    state["prompts"] += 1
    number = state["prompts"]
    open(os.path.join(OUT, "started-%d" % n), "a").close()
    update("working on: " + text[:40])
    if MODE == "limit" and number == 1:
        error = {
            "code": -32603,
            "message": "You've hit your limit",
            "data": {
                "errorKind": "rate_limit",
                "rateLimit": {"status": "rejected", "resetsAt": 4102444800},
            },
        }
        if os.environ.get("FAKE_ACP_LIMIT") == "plain":
            # What a provider with its own wording sends: a kind and a wait.
            error = {
                "code": -32603,
                "message": "Quota exceeded for this account",
                "data": {"kind": "quota_exceeded", "retryAfter": 3600},
            }
        send({"jsonrpc": "2.0", "id": rid, "error": error})
        return
    if MODE == "slow" and number == 1:
        time.sleep(float(os.environ.get("FAKE_ACP_SLOW", "3")))
    if MODE == "perm" and number == 1:
        for command in os.environ.get("FAKE_ACP_COMMANDS", "").split("\n"):
            if command:
                ask_permission(command)
    if MODE == "turns":
        commands = [c for c in os.environ.get("FAKE_ACP_COMMANDS", "").split("\n") if c]
        if number <= len(commands):
            ask_permission(commands[number - 1])
    if MODE == "steer" and number == 1 and n == 1:
        with cv:
            state["release"] = "wait"
            while state["release"] == "wait":
                cv.wait(20)
            reason = state["release"]
            state["release"] = None
        reply(rid, {"stopReason": "cancelled" if reason == "cancel" else "end_turn"})
        return
    reply(rid, {"stopReason": "end_turn"})


def release(reason):
    with cv:
        if state["release"] == "wait":
            state["release"] = reason
            cv.notify_all()
            return True
    return False


for raw in sys.stdin:
    raw = raw.strip()
    if not raw:
        continue
    rpc_log.write(raw + "\n")
    msg = json.loads(raw)
    method = msg.get("method")
    rid = msg.get("id")
    if method is None:
        entry = waiting.get(rid)
        if entry:
            entry[1] = msg.get("result", {})
            entry[0].set()
    elif method == "initialize":
        if INIT == "silent":
            continue
        if INIT == "error":
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "error": {"code": -32603, "message": "initialize failed"},
                }
            )
            continue
        result = {
            "protocolVersion": 1,
            "agentCapabilities": {
                "loadSession": CAN_LOAD,
                "sessionCapabilities": {"resume": {}} if CAN_RESUME else {},
            },
            "authMethods": json.loads(os.environ.get("FAKE_ACP_AUTH_METHODS", "[]")),
        }
        if os.environ.get("FAKE_ACP_INFO"):
            result["agentInfo"] = json.loads(os.environ["FAKE_ACP_INFO"])
        if STEERING:
            result["_meta"] = {"steering": {"supported": True}}
        reply(rid, result)
    elif method in ("session/new", "session/resume", "session/load") and MODE == "auth":
        send(
            {
                "jsonrpc": "2.0",
                "id": rid,
                "error": {"code": -32000, "message": "Authentication required"},
            }
        )
    elif method == "session/new":
        reply(rid, {"sessionId": "acp-sess-1"})
    elif method in ("session/resume", "session/load"):
        reply(rid, {})
    elif method == "session/set_mode":
        reply(rid, {})
    elif method == "session/prompt":
        text = msg["params"]["prompt"][0]["text"]
        threading.Thread(target=run_prompt, args=(rid, text), daemon=True).start()
    elif method == "_session/steering":
        if not STEERING:
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "error": {"code": -32601, "message": "Method not found"},
                }
            )
        elif release("steer"):
            reply(rid, {"outcome": "injected"})
        else:
            reply(rid, {"outcome": "promptRequired", "reason": "noRunningTurn"})
    elif method == "session/cancel":
        release("cancel")
    elif rid is not None:
        send(
            {
                "jsonrpc": "2.0",
                "id": rid,
                "error": {"code": -32601, "message": "Method not found"},
            }
        )

open(os.path.join(OUT, "closed-%d" % n), "w").close()
