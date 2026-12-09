# Troubleshooting

Find the symptom, read the cause, and do what the last column says. Error codes are listed in [Error codes](./reference/errors.md).

## Commands fail

| Symptom | Cause | What to do |
| --- | --- | --- |
| `database_busy` | Another command or the server held the project write lock for more than 5 seconds. | Run the command again. If it keeps happening, look for a stuck process holding the project. See [Saving and recovery](./concepts/saving-and-recovery.md#locks). |
| `task_is_draft` | The task is a person's draft: agents may not change it, and a send is refused. | Ask the person to finalize the draft in the web UI, and work on another task. Do not edit its `TASK.md`. |
| `task_in_backlog` | The task is in the Backlog, which an agent may not move or run. | Leave it: it starts only after a send, which a person makes (`agboard mv <id> todo --actor human`) or an agent makes when the user told it to. Work on another task. |
| `send_with_open_questions` | A person's send was refused because the plan has open questions. | Answer the named questions, or confirm the send with `--force` (CLI) or `ack: true` (API). |
| `epic_is_draft` | The epic is marked as a draft; the CLI may not edit its details or task order. | Wait for the person to save or discard the draft, or ask them to finalize it. `epic attachment` and membership changes still work. Do not edit its `EPIC.md`. |
| `task_is_done` | The task is Done; agents may not change it. | Ask the person to reopen it. |
| `acceptance_unmet` | An agent tried to move a task to Done while an acceptance condition is unmet or the frontmatter is invalid. | Verify the conditions and set `done: true` (the server then moves the task by itself), or fix the frontmatter. |
| `questions_unanswered` | An agent tried to set a task to Running, or move it to Done, while it waits for a person. | Wait for the answers with `message wait <question-id>`, or ask the person to answer on the board. |
| `question_answered` or `question_withdrawn` | The question already has an answer, or it was withdrawn. The first answer is final. | Read the question again (`message show <question-id>`) and use the recorded answer. |
| `start_blocked_by_questions` | Kept for compatibility; Sending no longer returns it. | Use `send_with_open_questions` above. |
| `folder_unbound` or `bound_project_missing` | The working folder is not bound to a project, or the project was deleted. | Name the project explicitly with `--project`, or ask the user to bind the folder. |
| `confirmation_required` | A deletion needs a human y/N in a terminal. | Ask a person to run it. There is no option to skip the question. |

## The board shows something unexpected

| Symptom | Cause | What to do |
| --- | --- | --- |
| A task is missing from the board and `problems` lists its `task.json` label | The task's record is malformed, has an unsupported `formatVersion`, or has unknown fields. | Read the `problems` entry: it names the file, field, and reason. The label names the database record, not a file, so there is no file to fix by hand; if the entry points to `TASK.md`, fix that file. The product never repairs a record. See [When files are invalid](./concepts/saving-and-recovery.md#when-files-are-invalid). |
| The body shows a warning and the conditions are empty | The frontmatter of `TASK.md` is not valid YAML. | Fix the frontmatter. The body is still shown meanwhile. |
| The page does not update after a CLI change | `serve` is not running, the notification was lost, or the shared area is on a network drive. | Reload the page. Changes are also detected from OS events, but network drives may not deliver them. See [Change notifications](./concepts/notifications.md). |
| A task stays Running after the agent crashed | The task was started by hand, not by the board. Running is self-reported there, and a task without a connection is not reset. | Move the task or set its state yourself with `state`. A card the board runs never stays Running: its state is derived from the run. |
| A card the board runs is Paused or Idle and you want to know why | The run state carries a reason (`stopped_by_person`, `rate_limited`, `auth_required`, `failed`, `ended_unmet`, `denied`, `slot_wait`, and so on). | Read `runState.reason` in `agboard show --json` or the card. The table is in [Derived run state](./concepts/tasks-and-states.md#derived-run-state), and the retry or hand-over that follows is in [Automatic recovery](./concepts/agents.md#automatic-recovery). |
| A queued run does not start and its reason is `slot_wait` | The agent already holds `maxSessions` sessions (3 unless set). There is no limit for the whole project. | Raise the agent's limit in its settings, or wait for a session to end. See [Choosing an agent and the write guard](./concepts/agents.md#write-guard). |
| `no_agent_for_role` | No live agent has the role the action needs (planning or execution). | Give an agent the role in the agent settings. |
| `state` or the agent-status route answers `managedByBoardRun: true` | The board runs the card or its epic now: the run waits to start or is in a session, so the card's state follows the run. | Nothing to fix. Once the run is over, the state can be reported again; stop the run to end it now. |
| `orchestrator_refused` from `orchestrate request` | The chat was started by the board, or holds a board connection. Only a chat the user opened can be approved. | Run `orchestrate` in your own Claude Code or Codex chat. See [The orchestrator connection](./concepts/agents.md#orchestrator-connection). |
| After a restart the server log says `stopping orphan` | The scheduler found a provider process left over from the earlier server and stopped it before resuming the run. | Expected. See [Orphan collection](./concepts/agents.md#orphan-collection). |
| The board shows "Disconnected" | The SSE connection dropped. | The browser reconnects by itself and then reloads the board. |

## Servers and waiting

| Symptom | Cause | What to do |
| --- | --- | --- |
| `already_serving` | Another `serve` runs on the same data area. | Use that one, or stop it first. If it was started automatically, `agboard serve -d` keeps it running. |
| `port_in_use` | The port given to `serve` is taken; the reason says whether another Agent Board server or another program holds it. | Pick another port with `--port`. Keep 7420 free for normal use; tests must use another port or port 0. |
| `local_network_denied` | The OS or a sandbox does not let `agboard` use `127.0.0.1`. | In Codex, run `agboard setup`. Elsewhere, run the command outside the sandbox. |
| `board_unavailable` from `message ask`, `message wait`, or the hook | Autostart is off, the server could not start, the server in `serve.json` does not answer, or the connection failed. It is a technical failure, not an answer. | Read the reason. When it names `serve.log`, read that file. When it names a pid, run `agboard stop`. For questions already saved, run `message wait <question-id>`. |
| A test starts a server on 7420 | The test runs `agboard` without `AGBOARD_AUTOSTART=0`. | Set `AGBOARD_AUTOSTART=0`, or `AGBOARD_AUTOSTART_PORT=0` in a test of autostart itself. |
| A test opens a browser window | The test runs `agboard` with autostart on and without `AGBOARD_OPEN_BROWSER=0`. | Set `AGBOARD_OPEN_BROWSER=0`. A test of opening sets `AGBOARD_BROWSER_OPENER` to a script that records the address instead. |
| An automatic server did not open the board | A board page connected within the grace period, or opening is off. | Read `serve.log`: it says `Opened …`, `Did not open …` with the reason, or `Could not open …`. See [Opening the board](./concepts/server-and-ui.md#opening-the-board). |
| `cursor_invalid` | The cursor is malformed or belongs to another project. | Take a fresh `cursor` from `snapshot` for the same project. |
| `message ask` or `message wait` exits 5 | The `--timeout` passed before every question was answered. The questions stay open. | Run `message wait <question-id>` again. |

## Hooks

| Symptom | Cause | What to do |
| --- | --- | --- |
| `AGBOARD_ERROR` with `context_too_large` | The progress table exceeds 256 KiB. | Make the table smaller (finish or split tasks). Do not make board-dependent changes until a table can be read. |
| `AGBOARD_ERROR` with `folder_unbound` | The folder is not bound. | Bind the folder to a project, or name the project explicitly. |
| The hook does not run | The hook is not registered, or `agboard` is not on `PATH`. | See [Set up your agents](../guide/delegate/agents.md#set-up-your-agents) and check `command -v agboard`. |

## Building and testing

| Symptom | Cause | What to do |
| --- | --- | --- |
| `cargo build` stops with `Run "pnpm --dir web build" first.` | The Rust build embeds the web UI, which is not built. | Run `pnpm --dir web install` and `pnpm --dir web build`, then build again. |
| A change does not show up through a hook | Hooks run the installed `agboard`, not your working tree. | Reinstall with `cargo install --path . --locked --force`. See [Set up and run](./getting-started/setup.md#install-from-source). |
| A test failed on port 7420 or touched my board | A test used the default port or data area. | Tests must set `AGBOARD_HOME` to a temporary directory and use an available port or port 0. |
| Times in a test differ by machine | A test reads the machine's time zone. | Format through a function that takes the zone, as `src/clock.rs` does. The web tests are already fixed to UTC. |
| `pnpm --dir docs build` reports a dead link | A page moved or a heading changed. | Fix the link; the build fails on dead links by design. |
