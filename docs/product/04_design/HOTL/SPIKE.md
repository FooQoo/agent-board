# HOTL verification spike: how the board talks to a running session

This record answers the open delivery questions of the HOTL epic with real runs. No product code was changed. Every run used a temporary data area (`AGPJ_HOME` pointed at a temporary directory), a temporary workspace, a test port, and trivial prompts. The real data area and the default port were never used.

Environment of the runs:

| Item | Value |
| --- | --- |
| OS | macOS 26.6.2 (Darwin 25.6.0, arm64) |
| Claude Code | `claude --version` gave `2.1.332 (Claude Code)` |
| Codex | `codex --version` gave `codex-cli 0.172.0` |
| Plugin | agent-project 2.0.0 enabled for both agents, so its hooks (SessionStart, PostToolUse, Stop) were active in every run |
| Date | 2026-11-29 |

The user's own unrelated hooks also ran in the Claude runs (status and cleanup hooks on Stop and SessionStart); they did not change any result below.

## Go / no-go table

| # | Question | Result | Decision |
| --- | --- | --- | --- |
| 1 | Claude Code live input over `--input-format stream-json` (append, interrupt, close) | Appending works while idle and while a tool runs, interrupt works, closing stdin exits 0 when no background task is left | **Go: live** for Claude Code (with the caveats in section 1) |
| 2 | Resume keeps the same id; cwd; Codex resume flags | Claude `--resume` and Codex `exec resume` both keep the same id. Claude resumes from another cwd. Codex `exec resume` rejects `-s`, `--sandbox`, `-C`, `--full-auto`, and accepts `-c` | **Go: resume** as the fallback path for both. Codex sandbox on resume must be set with `-c` |
| 3 | Codex live steering through `codex app-server` | `turn/steer` and `turn/interrupt` both work on a running turn | **Go: live** for Codex through `app-server` (experimental protocol, see section 3) |
| 4 | Orphaned children after the server dies | Claude survives and finishes. Codex aborts at its next write when stdout is a closed pipe, and finishes when stdout is a file. Pid plus start time is enough to recognise a process | **Go: recover orphans**, and write child output to a log file instead of a pipe |
| 5 | Plan mode headless can run `agpj` | Allowed commands run in plan mode with no denial. The model may still decline unless told; `ExitPlanMode` does not exist in `-p` | **Go: plan mode**, with an explicit prompt. `default` plus an allowlist also works as a fallback |
| 6 | Codex sandbox can run `agpj` against a data area outside the workspace | `workspace-write` alone fails on the data area. `--add-dir <data area>` (or `writable_roots`) fixes file writes. Loopback HTTP is blocked, which is only a warning. `read-only` cannot be fixed | **Go: writable-roots flag** for execution. Planning cannot use `read-only` when it must write the board |
| 7 | Stop hook `decision: block` loop risk | Blocks once per turn in `-p` and in stream-json, then lets the turn end. No loop | **Go**, no change needed |

## 1. Claude Code stream-json input

Command (the spike's own allowlist added `Bash(sleep:*)`):

```
claude -p --input-format stream-json --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools 'Bash(agpj:*),Bash(sleep:*)'
```

The parent kept stdin open and wrote one JSON line per message: `{"type":"user","message":{"role":"user","content":"..."}}`.

**Second message after the first result (idle).** Timeline (seconds): first message sent at 0.0, `result` at 3.0, second message sent at 12.0, a new `system/init` at 12.1, `assistant` text `second` at 14.6, a second `result` at 14.8. So a message sent while idle starts the next turn. Closing stdin at 24.0 ended the process with exit code 0 at 24.5.

**Second message while the first turn runs a tool.** The first message asked for `sleep 15`. The second message was sent at 6.0, while the Bash tool was running. The tool finished at about 19.7, then one `assistant` text `done\n\nextra` at 21.8 and one `result` at 22.0 with `num_turns=2`. So a message sent mid-turn is queued and joins the running turn after the tool result (it is not a separate turn and gives no separate `result`). Stdin close at 41.0 exited 0.

**Interrupt.** Request: `{"type":"control_request","request_id":"r1","request":{"subtype":"interrupt"}}`, sent at 8.0 during a `sleep 40`. Within the same second the process wrote `control_response` (`"subtype":"success"`), a user event `[Request interrupted by user]`, and `result` with `subtype=error_during_execution`. The process stayed alive and accepted a new message at 16.0 (`result` `success`, text `after`). So interrupt stops the current turn and keeps the session.

**What the events expose.** `system/init` carries `session_id`, and it is repeated at the start of every turn with the same value. Every turn ends with exactly one `result` event that carries `session_id`, `subtype` (`success` or `error_during_execution`), `num_turns`, `result`, and `permission_denials`.

**Caveats found**

- Claude Code refused a standalone `sleep 40` once ("use Monitor"), then ran it as a background task. After the interrupt the background task kept running. After stdin was closed the process did not exit until that background task ended (more than 20 seconds later), and it then started another turn on the task notification. Closing stdin ends the process cleanly only when no background task is running; the parent needs a kill after a grace period.
- Every Stop hook block adds a turn (see section 7), so `num_turns` can be 2 for one message.

**Decision: go for live delivery on Claude Code.** The worker must start the child with `stdin` piped (today it uses `Stdio::null()`), pass `--input-format stream-json`, and keep the writer end.

## 2. Resume

**Claude Code.** A one-shot run gave `session_id` `27506dc4-01aa-444a-8cb5-e8257c861119`. `claude -p --resume 27506dc4-... "msg"` returned a `system/init` and a `result` with the same `session_id` (the model also remembered the earlier turn). The id does not change on resume. `--fork-session` is the only way to get a new id (it returned `8d2522a2-...`).

The cwd did not matter in this version: the same resume from a different empty directory succeeded with the same id (exit 0, `is_error: false`), and the transcript stayed in the original project folder. Do not rely on this across versions; the worker already runs in the workspace.

**Codex.** `codex exec --json` printed `{"type":"thread.started","thread_id":"01a22694-7f0b-7211-becc-a7c36fb7ac80"}`. `codex exec resume 01a22694-... --json "msg"` printed `thread.started` with the same `thread_id`. Flags on resume:

| Flag on `exec resume` | Result |
| --- | --- |
| none | accepted |
| `-s read-only`, `-s workspace-write`, `--sandbox ...` | `error: unexpected argument '-s' found` |
| `--full-auto` | rejected |
| `-C <dir>` | rejected |
| `-c sandbox_mode="workspace-write"` | accepted (its effect on the resumed run was not verified) |
| `--ignore-user-config`, `--ignore-rules`, `--add-dir` | listed or accepted by `exec` (`--add-dir` was used on a fresh run, not on resume) |

The current `build_provider_command` already resumes Codex without a sandbox flag, which matches this. If the resumed run must keep a specific sandbox, set it with `-c`, and check the effect in the task that builds this.

**Decision: go.** Resume keeps one stable native id per session for both agents, so the stored `native_id` stays valid.

## 3. Codex live steering (`codex app-server`)

`codex app-server --listen stdio://` speaks JSON-RPC lines on stdio. The schema (`codex app-server generate-json-schema`) lists `initialize`, `thread/start`, `turn/start`, `turn/steer`, and `turn/interrupt`. The command is marked experimental.

Messages used (each is one JSON line; `jsonrpc` was included):

1. `initialize` with `{"clientInfo":{"name":"spike","title":"spike","version":"0"},"capabilities":{}}`, answered with the user agent (`spike/0.172.0 ...`), then the `initialized` notification.
2. `thread/start` with `{"cwd":"<workspace>","sandbox":"workspace-write","approvalPolicy":"never"}`, answered with `thread.id`.
3. `turn/start` with `{"threadId":...,"input":[{"type":"text","text":"Run the shell command `sleep 20` once, then reply with the word done."}]}`, answered with `turn.id`; notifications `turn/started`, `item/started`, and so on follow.
4. `turn/steer` with `{"threadId":...,"expectedTurnId":<turn id>,"input":[{"type":"text","text":"Also reply with the word extra after done."}]}`, sent about 7 seconds into the `sleep 20`.

Steer result: the response was `{"turnId": <same turn id>}` at once, a `userMessage` item with the steer text appeared, the sleep finished, and the final `agentMessage` was `done extra`. One `turn/completed` ended the turn. So steering is delivered into the running turn.

Interrupt result: `turn/interrupt` with `{"threadId":...,"turnId":...}` during `sleep 40` returned `{}`, `turn/completed` came at once, the `sleep` process was gone, and a following `turn/start` ("Reply with the word after.") worked on the same thread (answer `after`). Closing stdin ended the app-server with exit 0.

Server requests (approvals) did not occur with `approvalPolicy: "never"`; a real integration must answer them if it uses another policy.

**Decision: go for live delivery on Codex through `app-server`.** It is a second launch path, not a flag on `codex exec`: the worker would own a JSON-RPC client and map `thread/started`, `item/*`, and `turn/completed` to what it reads from `exec --json` today. Because the protocol is marked experimental, keep `exec resume` plus the hook as the fallback for Codex. Thread ids from `app-server` are the same kind of id that `exec resume` takes (not cross-tested here).

## 4. Orphaned children

The child was started like `worker.rs` does it (`stdin` null, `stdout` piped, `stderr` null) by a parent process that read the pipe, and the parent was then killed with `kill -9`. The child was re-parented to pid 1 each time.

| Child | Output | Result after the parent died |
| --- | --- | --- |
| `claude -p ... stream-json` | pipe (read end closed) | Kept running, finished the tool, wrote the final answer `finished` to its session transcript, and exited by itself about 25 seconds after start. Not killed by SIGPIPE |
| `claude -p ... stream-json` | log file | Same, and the log file holds the full stream including `result` |
| `codex exec --json` | pipe (read end closed) | Ran until the tool finished, then wrote `turn_aborted` to its session file and exited: its next write to the broken pipe ended the turn. The answer was lost |
| `codex exec --json` | log file | Finished: `task_complete` with `last_agent_message: finished`, and `turn.completed` in the log file |

So the child neither hangs nor is killed by a signal; Claude Code ignores the broken pipe, and Codex aborts its turn at the next write. A log file avoids the problem for both and also lets a restarted server read what the child wrote.

**Recognising the same process.** `ps -o lstart` gives the start time of a pid to the second on macOS (for example `Nov 29 18:15:45 2026`). A pid plus that start time is enough in practice, because a reused pid starts later than the recorded time. For a stronger key use the kernel start time with microseconds (macOS `proc_pidinfo` `PROC_PIDTBSDINFO`, fields `pbi_start_tvsec` and `pbi_start_tvusec`). On Linux, field 22 (`starttime`, in clock ticks since boot) of `/proc/<pid>/stat`, together with the boot id (`/proc/sys/kernel/random/boot_id`), identifies a process across pid reuse; this was reasoned from the kernel interface and not run here. Also compare the command line, so a recycled pid running another program is not killed. Note that `ProcessIdentity.fingerprint` is currently the placeholder `pid-<pid>`, so it must be replaced by the start time.

**Decision: go for orphan recovery** (find the child by pid and start time, stop it, then resume). Write child output to a log file in the data area rather than a pipe. An orphan loses its stdin, so it cannot receive live messages: stop it, then resume with `--resume` or `exec resume`.

## 5. Plan mode headless

Setup: a temporary board with `AGPJ_HOME` set, a project bound to the temporary workspace, and `claude -p --permission-mode plan --allowedTools 'Bash(agpj:*)'`.

- Run A (generic prompt: "run these two commands... also create a file"): the model did not run the commands. It wrote a plan file and said plan mode was on. No permission denial was reported (`permission_denials: []`). So this is the model following plan mode, not a block.
- Run B (prompt that says the commands only write to the board data area and are expected): both `agpj` commands ran in plan mode: `Created epic PLB Plan B.` and `Created #1 Task for B.` (a Backlog task), tool results `is_error: false`, `result` `success`, no denials.
- Run C: a read-only command (`ls`) ran. `Write` to a project file was refused by plan mode. `ExitPlanMode` is not available in `-p` (a `ToolSearch` for it found no match), so the process never waits for a plan approval; it simply ends the turn and exits 0. Plan mode writes its plan file under the user's `~/.claude/plans` folder, and the agent hook then reported "edited a file with no task in Doing".
- Fallback checked: `--permission-mode default` with `--allowedTools 'Bash(agpj:*),Read,Grep,Glob,Bash(ls:*)' --disallowedTools 'Edit,Write,NotebookEdit'` ran `agpj add ... --backlog` (`Created #2 Task D.`). `Write` was not even offered to the model (the deny rule removes the tool), and read-only `git status` ran without being on the allowlist.

Gotcha: `--allowedTools` and `--disallowedTools` take a variable number of values, so a prompt placed after them is read as a tool name (error: `was read as a value of --disallowedTools`). Put the prompt after `--` or place another flag after the list. `providers.rs` already orders the flags for this.

**Decision: go for plan mode**, and the prompt must say that registering the plan with `agpj` is the job (an agent that plans without being told tends to write only a plan file). Keep `default` plus a read-only allowlist and denied edits as the documented fallback.

## 6. Codex sandbox

Workspace: a temporary git repository. Data area: a temporary `AGPJ_HOME` outside the workspace, with a server running on a test port. The command was `agpj --project demo history add 1 --reason ...` run by `codex exec --json -C <workspace>`.

**Surprise that hides the real result.** `agpj setup` writes the rule `prefix_rule(pattern=["agpj"], decision="allow")` into the Codex rules folder. With that rule, `agpj ...` ran outside the sandbox and succeeded with exit 0 even under `-s read-only`. A variant of the same command wrapped in a stderr redirect no longer matched the rule, ran sandboxed, and failed. The results below use `--ignore-rules -c approval_policy="never"` to see the sandbox alone.

| Flags | `agpj history add` | Notes |
| --- | --- | --- |
| `-s read-only` | exit 1: `Error: cannot write <data area>/shared/projects/<id>/.internal/write.lock. Reason: Operation not permitted (os error 1)` | Cannot write the board at all |
| `-s read-only --add-dir <data area>` | exit 1, same error | `--add-dir` does not make a read-only sandbox writable |
| `-s workspace-write` | exit 1, same error | The data area is outside the workspace |
| `-s workspace-write -c 'sandbox_workspace_write.writable_roots=["<data area>"]'` | exit 0, prints `Saved. The open board is not updated: serve.json names the server on port ..., which is not running.` | File writes work. The note is a warning: the loopback call to the server is blocked |
| `-s workspace-write --add-dir <data area>` | exit 0, same warning | Same as `writable_roots` |
| `-s workspace-write --add-dir <data area> -c 'sandbox_workspace_write.network_access=true'` | exit 0, no warning | Loopback reachable, so the running server is told at once |

A direct probe showed the same limits: under `read-only`, `touch` in the workspace failed; under `workspace-write`, `touch` in the workspace worked and `touch` in the data area failed; `curl http://127.0.0.1:<port>/` returned curl exit 7 in both modes (and `200` outside the sandbox). `agpj` still saves the file and exits 0 when only the loopback call fails, and the server learns of the change through its file watcher.

**Decision.** Execution sessions: keep `-s workspace-write` and add `--add-dir <data area>`; add `network_access=true` only if instant server notification matters. Planning sessions cannot use `-s read-only` if they must write the board; use `workspace-write` with `--add-dir` and an instruction not to edit files, or rely on the installed `agpj` allow rule (which only holds where `agpj setup` ran and only for commands that start with `agpj`). Codex stays in scope.

## 7. Stop hook loop risk

The plugin's Stop hook (`agpj hook --agent claude`) blocks when a reminder applies. A temporary board with one Todo AI task made it apply (the `next-task` reminder).

- `claude -p`: assistant said `ok`, the Stop hook blocked once (`Stop hook feedback: Agent Project turn-end checklist ... No AI task is running and task #3 is next`), the model answered `ok` again, and the run ended. `result` reported `num_turns=2`. The transcript has two `stop_hook_summary` records. No third round.
- stream-json with two user messages: the first message gave the same single block and `result` with `num_turns=2`. The second message got `num_turns=1` (the reminder is given once per session for the same task, and the hook does nothing when `stop_hook_active` is true).

So the block repeats at most once per turn and cannot loop in either mode. The cost is one extra model turn per blocked turn. The Codex Stop hook ran in the app-server and `exec` runs without a block loop (its configured hooks showed as started and completed once per turn); a Codex block was not forced here.

**Decision: go**, no change. If the live path is built, expect one extra turn and one extra `assistant` message after a turn that triggered the checklist.

## Findings that change the epic plan

1. **Mid-turn messages join the running Claude turn.** A message sent during a tool run gives no separate `result`; the answer to both comes in one `result`. The delivery code must not wait for one `result` per message. Track delivery with the user echo or the next `result`, not a count of results.
2. **Background tasks keep a Claude process alive after stdin is closed**, and can start another turn. Stopping a session needs interrupt, close stdin, a grace period, then kill.
3. **Codex steering is a different launch path** (`codex app-server`, JSON-RPC, experimental). Plan one task for the app-server client and keep `exec resume` plus the hook as the fallback, so Codex live delivery can be switched off.
4. **Use log files for child output, not pipes.** Codex dies at its next write after the server dies; Claude does not. A log file also gives a restarted server the full history.
5. **The `agpj` allow rule hides sandbox failures.** On a machine where `agpj setup` ran, `agpj` commands run outside the Codex sandbox, so a test of the sandbox must use `--ignore-rules`. Build the execution command with `--add-dir <data area>` anyway, so it also works where the rule is missing or the command does not start with `agpj`.
6. **Codex resume cannot take `-s`.** Set the sandbox with `-c` on resume, and verify its effect in the task that builds the command.
7. **`ProcessIdentity.fingerprint` is a placeholder (`pid-<pid>`).** Orphan recovery needs the real start time stored with the pid.
8. **Plan mode needs an explicit prompt**, writes a plan file in the user's Claude folder, and has no `ExitPlanMode` in `-p`. Do not wait for a plan approval from the process; the plan is the epic and tasks the agent registers.
9. **The user's own hooks run in headless sessions** and can add noise or time (status and cleanup hooks were seen in the Claude runs). Parse events by type and `subtype`, never by position.
10. **Product docs folder.** `docs/product/` did not exist on `main` when this record was written; this file creates the first page under it.
