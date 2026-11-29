# Listen for tasks in one session

Use this procedure only when the user explicitly asks you to listen for work. It keeps one already-open agent session working through one project's eligible tasks in order. It does not start an agent, resume a closed conversation, or claim tasks. The plugin's `wait` skill (`/agent-project:wait`) is the form of this procedure that never ends on idle: it uses 3600 seconds when no timeout is given and starts the wait again after `idle_timeout`. See "Keep listening without ending on idle" below.

## Start listening

1. Resolve the project using the normal project selection rules (in the main Skill, `agpj skills`), unless the user specifies an explicit project. Use its current name for commands; the wait operation resolves the name once and then follows that immutable ProjectId through a rename. Never broaden the session to other projects. If the folder is not bound (`folder_unbound`), do not start listening: tell the user to bind it themselves in a terminal (and to run `agpj setup` if Agent Project is not set up yet), as the project selection rules describe.
2. Confirm the idle timeout in seconds. It must be a positive integer from 1 to 86,400. There is no default. If the user has not specified it, ask with `message ask` on a relevant AI task, with choices, and wait for the answer in this session. Do not silently invent a duration.
3. Read the complete project snapshot and inspect every AI task's `agentStatus` before entering or resuming the listener; `progress` leaves waiting tasks out of its groups (use `ls --awaiting-answer`). If any task is `running`, or has `awaitingAnswer` while in Todo or Doing, resolve that work first. An open question on the task this session is working on blocks the session until it is answered or withdrawn (an unrelated AI task in Backlog, Todo, Doing, or Done with an open question is not selected and does not block selecting other ready work); after a `timeout`, wait again with `message wait <Q-id>...`. If no AI task is `running`, a `paused` task in the Doing lane may be continued without resetting its lane.
4. Start the listener with the normal shell execution tool:

   ```sh
   agpj --project "<current project name>" wait --until task --idle-timeout <seconds> --json
   ```

   Do not add `--after` or `--timeout`; task mode requires `--idle-timeout`. Keep the command running in this session until it returns. Do not use a separate background agent or external session-resume mechanism.

## Process one returned task

The command returns a single task as soon as any eligible task exists, including tasks created before listening began. Eligible tasks are AI-owned, in Todo or Doing, with `agentStatus` `idle` or `paused` and `awaitingAnswer` false, not in the Backlog, not a person's draft, and not archived. The order matches the progress table: epics sorted by ID, saved waves within each epic then task ID, then ungrouped tasks by ID. It does not prioritize creation time.

The output includes `projectId`, `cursor`, the task, `taskPath`, and `documentPath` (the epic's `EPIC.md` path; null without an epic). It does not change task state or reserve the task. Before acting:

1. Read the returned task's latest `TASK.md`, its epic `EPIC.md` when present, attachments, and relevant history. Re-read the current project state and check that the task is still Todo or Doing and neither `running` nor waiting (`awaitingAnswer`).
2. Preserve the user's original request, including its `## 元の依頼` section and image attachments. Review and clarify the title using the normal work loop's title rules (in the main Skill, `agpj skills`) before starting; keep a title that is already clear. Structure the description and acceptance conditions only as needed to carry out and verify the same request. For `BUG` and `ENHANCEMENT`, follow the fixed-body exception in `agpj skills fixed-epic-bodies`: keep task plans and results in the task, without appending to the epic body. Never treat an empty acceptance list as proof of completion.
3. Check the plan, dependencies, and any task-specific boundary. Task selection is not authorization. A task that refers to an open question is awaiting an answer and is never returned. If the task is a request for work of more than one task, plan it as in `agpj skills planning`, with the returned task referring to the questions that change the plan. If an implementation decision or required confirmation is missing, leave the task unstarted and ask with `message ask`. Do not skip to a later task while the same session is waiting for that answer.
4. Only when ready to begin, move a Todo task to Doing and set it to Running, each with a reason. If it is already in Doing, leave the lane unchanged and set it to Running. Work within the request and project policy. Record a decision that matters later as `agpj skills work-loop` describes. If a new decision is needed, and it is one of the four cases (in the main Skill, `agpj skills`), ask with `message ask` in the same session. While listening, ask and wait on the board only, and wait again with `message wait <Q-id>...` after a `timeout`. It waits by default; add `--no-wait` only when the user explicitly asks to register the question and return immediately. After a waiting command returns, follow "After an answer" in `agpj skills waiting`. Only the task this session is working on is waited for; an AI task in Backlog or Done with an open question is never selected and never blocks other work.
5. After verification, record a concise result and the verification in the task body, and mark only verified acceptance conditions done. Attach an image when visual proof is useful. Let Agent Project complete an eligible task automatically; do not manually move it to Done. Respect any project boundary for commits, pushes, or pull requests.

When the task is resolved, or work on it cannot continue and the reason is recorded with `history add`, call `wait --until task --idle-timeout <seconds> --json` again.

Pause a task only when the stalled-task reminder flags it and you are not working on it. A task that is still `idle` or `paused` in Doing stays eligible, so calling wait again can return the same task at once. Do not loop on it:

- If the task waits on a person, ask with `message ask`. An open question sets `awaitingAnswer` and pauses the task if it is running, and taking in the last open answer resumes it; `wait --until task` never returns such a task, and the session then waits for the answer as above.
- If the task cannot continue for another cause, such as an external service that is unavailable, record why with `history add`, and remember the task in this session; a task you paused yourself is one of these, and you must not take it again until its cause is resolved. Then handle it the same way whether it is `idle`, `paused`, or still `running` (`wait --until task` never returns a `running` task, and returns an `idle` or `paused` one at once):
  - Do not call `wait --until task` while the blocked task is unchanged, and do not set it to Running.
  - Block with `agpj --project "<current project name>" wait --after <cursor from the latest output> --timeout <the same number of seconds as the idle timeout> --json` until the project changes, so the listener keeps its idle bound.
  - After each change, first take in pending answers and requests from the progress table, as for any other wait. Then read the blocked task. If it is no longer eligible (archived, moved out of Todo or Doing, or no longer owned by AI), stop blocking and call `wait --until task` again. Once its cause is resolved (an answer, a change by a person, or new history by someone else), continue its work; if it is still `running`, leave its state as it is. Otherwise block again.
  - On `wait_timeout`, finish the listener loop and do not call `wait --until task` again. Report the blocked task, its reason, and that the wait for a change timed out; do not report that no eligible task exists. The plugin's `wait` skill starts the wait again.
  - Because the selector returns the first eligible task in order, tasks after a blocked `idle` or `paused` task are not returned while it stays eligible. If the user needs those tasks done, report the blocked task and stop listening instead of waiting.

Every call gets a fresh idle interval. An unrelated change does not reset the active call's deadline.

## Endings and interruptions

- `{"kind":"idle_timeout", ...}` is a successful exit (code 0). Finish the listener loop and report that the chosen interval passed with no eligible task. It does not mean any earlier task succeeded.
- `{"kind":"task", ...}` is a successful single-task result. Inspect and process it before calling wait again.
- `{"kind":"answers", ...}` lists answers to your questions that no agent has taken in. Read each with `message show <id>`, act on it, and take it in with `message accept <id> --actor ai` (see Take in an answer in the main Skill, `agpj skills`) before calling wait again; until accepted, the next wait returns the same answer. Answers come before requests, and requests before tasks.
- `{"kind":"requests", ...}` lists the open requests a person sent. Read one with `message show <id>`, take it with `message accept <id> --actor ai` (see Accept a request in the main Skill, `agpj skills`), plan it as `agpj skills planning` describes (a Backlog plan only when the request asks for the plan only), and handle it before calling wait again; until accepted, the next wait returns the same request.
- `local_network_denied` means the environment does not allow local network connections. Stop and tell the user the reason it gives; do not retry.
- `board_unavailable`, malformed project data, a mismatched server, or `project_not_found` is an error, not an empty board. Stop and report the error and its recovery step; do not start another wait as an automatic retry.
- Invalid arguments are usage errors. Fix the command rather than interpreting them as idle completion.
- If the wait or agent session is interrupted, do not report normal idle completion. On a human-started resumption, fetch a fresh complete snapshot and task history, inspect every AI task by `agentStatus`, and resolve any `running` or `awaitingAnswer` work before listening again. When all AI tasks are `idle`, Doing tasks remain eligible. A closed session is not resumed automatically.

## Difference from waiting for a change or an answer

- `wait --after <cursor> [--timeout <seconds>]` waits for a project version change and returns a snapshot. Its optional timeout is an error (`wait_timeout`), not a successful idle ending.
- `message ask --task <id> --questions-json <json>` waits for the answers to its questions in the same command, 600 seconds by default. `message wait <Q-id>...` waits again. `--no-wait` registers the questions and returns immediately. A timeout or interruption never withdraws a question.
- `wait --until task --idle-timeout <seconds>` waits for one eligible task and returns it, or exits normally with `idle_timeout` after a continuous interval with no eligible task.

All three use the event-driven wait engine. They have different conditions and return values; never interpret one mode's timeout or result as another mode's success.

## Keep listening without ending on idle

The plugin's `wait` skill (`/agent-project:wait`) follows this part. It keeps one session attached to one project and working until the user stops it. It does not end when the board is idle; that is the difference from the one-off request above, which ends at `idle_timeout`.

- Use 3600 seconds when the user gave no idle timeout, and do not ask.
- Never broaden the session to other projects. If the folder is not bound (`folder_unbound`), report it and stop.
- **Claude Code**: a long command in the foreground is stopped by the harness. Run the wait with the Bash tool's `run_in_background` option, end your turn, and continue when its completion notification arrives. Read the result from the notification's output. A background command has its own time limit, so give it a `timeout` longer than the wait (3900000 milliseconds for 3600 seconds). If the harness stops the wait anyway, treat that like `idle_timeout` and wait again.
- **Codex**: run the wait in the foreground. It blocks until it returns.
- When a wait times out, returns `idle_timeout`, or returns with nothing left to do, run the same wait again immediately, within a few seconds. Do not summarize, report completion, or ask whether to continue. Run the next wait before long optional work, such as a final summary.
- When a task needs a decision that is a person's, register it with `message ask --no-wait --task <id> ...`, record that the task waits for the answer, and go back to the loop. A task with an open question is never returned, so the session keeps working on other tasks while it waits.
- Stop only when the user interrupts or asks you to stop, or on an error listed above. Report the error and its recovery step.
