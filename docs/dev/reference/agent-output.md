# Hook, progress, and message output

The JSON that agents receive. The pieces are explained in [Agent integration](../concepts/agents.md). Task and epic fields are described in [Shared files](./files.md#task-json-and-snapshots).

## Progress table

`agboard progress --json` and the hook return the same table. A session the board started for a card or an epic gets, from the hook, the table of those cards only: `epics`, `unassigned`, `nextTasks`, `finalResultMissing`, `epicsToClose`, the optional `awaitingAnswer` and `done` lists, the `requests` and `answers` aimed at other cards, and the `reminders` that name something else are narrowed (see [Cards of a board run](../concepts/agents.md#cards-of-a-board-run)). `agboard progress` itself always prints the whole table.

The table has this shape:

```json
{
  "fetchedAt": "2026-10-17T00:48:47Z",
  "project": { "id": "ef18518d…", "name": "agent-board", "createdAt": "2026-10-10T22:59:43Z" },
  "version": "781ad752…",
  "cursor": "f1:ef18518d…:781ad752…",
  "locale": "ja",
  "epics": [
    {
      "id": "SPEC-MIGRATION",
      "name": "Move the specifications into the repository",
      "documentPath": "…/epics/SPEC-MIGRATION/EPIC.md",
      "wavesError": false,
      "tasks": [
        {
          "id": 98,
          "title": "Clean up after the merge",
          "assignee": "ai",
          "taskStatus": "todo",
          "agentStatus": "idle",
          "draft": null,
          "plannedVersion": "v1.8.0",
          "acceptance": { "done": 0, "total": 3 },
          "acceptanceError": false,
          "taskPath": "…/tasks/98/TASK.md"
        }
      ]
    }
  ],
  "nextTasks": [
    {
      "id": 98,
      "title": "Clean up after the merge",
      "epicId": "SPEC-MIGRATION",
      "taskPath": "…/tasks/98/TASK.md",
      "agentStatus": "idle",
      "why": "next_in_epic"
    }
  ],
  "unassigned": []
}
```

- Only Todo and Doing tasks that are not waiting for a person appear. Tasks are grouped by epic in `waves` order; tasks without an epic are in `unassigned`.
- Each task carries `plannedVersion`, the version it is planned for; the field is left out when the task has none. `progress --version VERSION`, `--release-version`, or `--unplanned` (not the hook) narrows `epics`, `unassigned`, `nextTasks`, `finalResultMissing`, `awaitingAnswer`, and `done` to the tasks of one version. The filter only hides: readiness is decided on the whole board first, so `nextTasks` never gains a task because its blockers are hidden, and it holds the first three ready tasks the filter keeps. An epic with no remaining task is dropped; `requests`, `answers`, `epicsToClose`, and `reminders` are not narrowed.
- `nextTasks` is always present and holds at most three AI tasks to pick up now: `{ "id", "title", "epicId", "taskPath", "agentStatus", "why" }`. `epicId` is `null` for a task without an epic, and `agentStatus` is `idle`, `running`, or `paused`. `why` is a stable value: `stalled` for a Running AI task in Doing with no history entry for 30 minutes (`STALE_RUNNING_MINUTES`), `resume` for a Doing task that is Idle or Paused and does not wait on an open question (after the answer; with automatic resume it is rare), `next_in_epic` for an Idle Todo task. Stalled tasks come first, then the other Doing tasks, then Todo; within each group the order is the progress table's (epics in table order, each epic's `waves` order, tasks without an epic last). Backlog tasks, a person's drafts, tasks that wait for an answer (`awaitingAnswer` true), Running tasks that are not stalled, human-owned tasks, and Done or archived tasks are never listed; the array is empty when none qualifies. A Todo task is not listed while a non-archived task of an earlier wave of its epic is not Done; the tasks of one wave are listed together. The cards of the `BUG` and `ENHANCEMENT` epics keep no order and are never held back. Other dependencies between tasks are prose in `EPIC.md` and are not evaluated, so an agent reads the epic document before starting one.
- With `--include-awaiting-answer` and `--include-done COUNT` (on `progress` and `hook`), the table also has an `awaitingAnswer` array and a `done` array. `awaitingAnswer` holds AI Todo and Doing tasks whose `awaitingAnswer` flag is true (a waiting task is listed only here, never in the epic groups or `nextTasks`), in ID order, each with a `question`: the open question with the smallest ID, up to 200 characters. `done` holds the `COUNT` most recently completed tasks, newest first, limited to epics that still have a Todo or Doing task. Without the options neither field is present.
- Every task object in the progress table, `show`, `ls`, snapshots, and hook snapshots carries the boolean `awaitingAnswer` next to `openQuestionIds` and the `pendingRequestId`, `pendingReason`, and `pendingChoices` fields. It is true for any waiting task, whatever its assignee or lane, and never replaces `agentStatus` (`idle`, `running`, or `paused`). `agboard ls --awaiting-answer` lists only waiting tasks; `ls --state` takes `idle`, `running`, or `paused`.
- When a person's request is open (not accepted and not withdrawn), the table has a `requests` array in ID order. Each entry is `{"id":"Q-3","createdAt":"…","title":"…"}`: `title` is the first non-empty line of the request as plain text, without Markdown marks (heading, list, and quote markers, emphasis, code, and links), up to 80 characters (longer ones end with `…`). Without an open request the field is absent. An agent reads the whole text with `message show` and takes the request with `message accept`.
- When a person has answered a question and no agent has taken the answer in (the reply has no `acceptedAt`), the table has an `answers` array in ID order. Each entry is `{"id":"Q-12","title":"…","tasks":[21,22],"choiceId":"keep","choiceLabel":"Keep","text":null,"answeredAt":"2026-11-17T09:00:00Z"}`, plus `imagePaths` (the absolute paths of the pictures the person attached, left out when there are none): `title` follows the same rule as a request's title, `tasks` lists the unarchived tasks that refer to the question, and `choiceId`, `choiceLabel`, and `text` are `null` when the answer has no such part: a note-only answer to a question with choices has `choiceId` and `choiceLabel` `null` and `text` set. Without such an answer the field is absent. An agent reads the whole answer with `message show` and takes it in with `message accept`.
- When an AI task has at least one acceptance condition, all of them done, and no `--final` result, the table has a `finalResultMissing` array in ID order, at most five entries: `{"id":21,"title":"…","taskPath":"…/tasks/21/TASK.md"}`. A Backlog task is never a candidate. A task is listed while it is still in Todo or Doing, and for 24 hours after its lane changed to Done, which covers automatic Done happening before the agent writes the result. Drafts, human tasks, archived tasks, and tasks with invalid conditions are never listed. The agent records `result add --final` for each entry, and recording it removes the entry. Nothing is blocked or delayed: automatic Done does not wait for the result. Without such a task the field is absent.
- `epicsToClose` lists epics (other than `BUG` and `ENHANCEMENT`) whose unarchived tasks are all Done and whose `EPIC.md` body still has an unchecked `- [ ]`, in ID order: `[{"id":"SPEC-MIGRATION","name":"…","documentPath":"…/epics/SPEC-MIGRATION/EPIC.md"}]`. It is left out when none qualifies.
- A running AI task carries `lastActivityAt`, the time of its latest history entry or, when it has none, of its last run-state change: `{"id":98,…,"agentStatus":"running","lastActivityAt":"2026-11-20T03:12:00Z"}`. An AI task in Doing with a `--final` result carries `"hasFinalResult": true`. Both are left out otherwise. The `stale-running` and `conditions` rules read them.
- A task the board runs carries `runState` in `show`, `ls`, and the progress table when it has a reason to show: `{"state": "paused", "reason": "rate_limited", "retryAt": "2026-12-01T14:05:00Z", "startable": false, "source": "scheduler"}`. `agentStatus` of the same task is the derived state. The reasons are listed under [Derived run state](../concepts/tasks-and-states.md#derived-run-state). `agboard ls` and `agboard show` print the reason after the state, for example `paused: rate_limited until 2026-12-01T14:05:00Z`.
- `ls --json` gives every task `usage`, and `show --json` adds `usage` and `usageByRun`: what the card's runs used, as the usage object of [`GET …/tasks/{id}/usage`](./web-api.md) (tokens, the cost the provider reported, and how many attempts reported or not), or `null` when no attempt reported. The progress table and the hook carry no usage. An unreadable run database leaves `usage` `null` and fails nothing.
- An AI task in Todo or Doing that has [result plans](./files.md#result-plans) not yet delivered carries `resultPlans`: `[{"id":"RP-2","content":"The working endpoint","condition":"When the endpoint answers its first request","final":false}]`. It lists only the plans with no saved result (`deliveredResultVersion` null in `show`), in plan order, with `content` and `condition` cut to 300 characters; `show` has the full text. Delivering one with `result add <id> --plan RP-<n>` removes it from the next table, so the remaining plans are the ones still to deliver, and an agent that resumes from another session reads the same list from a fresh `progress` or the hook, with no extra command. The field is left out when nothing is undelivered, for a task with no plans or unreadable plans, and for human, Backlog, Done, and archived tasks. The text form of `progress` prints one `undelivered RP-n: … - deliver when: …` line under the task. It is a field of the task entry, not a top-level field, so it needs no nudge rule: the skills (`planning`, `results`, `work-loop`) tell the agent to read it when it starts or resumes.
- `reminders` lists what the [nudge rules](../concepts/agents.md#nudge-rules) that read only this table found: `[{"rule":"final-result","kind":"definite","text":"Task #21 has all conditions met but no final result: record agboard result add 21 --final ...","taskId":21}]`. `rule` is the rule's id. `kind` is `definite` for a violation the rule verified and `check` for something the agent should judge. `text` is the reminder. `taskId`, `messageId`, and `epicId` appear only when the reminder is about one. The entries follow the registry order. The hook attaches the table during work, so the reminders reach the agent without a command. Without a reminder the field is absent. The existing fields are unchanged.
- There are no bodies and no history. Agents read the `documentPath` and `taskPath` files they need.
- `cursor` names the project and its content version, `f1:<ProjectId>:<version>`.
- `locale` is the language saved in the board's settings (`"ja"` or `"en"`), and it is the required language of everything an agent writes onto the board: titles, bodies, acceptance conditions, epics, questions and choices, history reasons, and results. It overrides the conversation language and the language of the task body; chat replies keep following the user's language. It is read from `<data-root>/.internal/preferences.json` without the server on every call, so a change applies to the next write. It is absent only when no language is saved or the file is missing or invalid; then an agent uses the user's conversation language. When it is present, the CLI refuses new agent text in the other language with `content_language_mismatch` (see [Errors](./errors.md)). The text form of `agboard progress` does not show it.
- The paths appear only in local CLI and hook output, never in remote JSON.
- The earlier `planPath` field is no longer produced or accepted. See the [data guide](../../guide/operations/data.md).

The table also carries `"mode": "sleep"` while the project is in that mode. The key is absent in the default sparring mode, so an agent reads a missing `mode` as sparring. The mode is saved per project in the data area (`.internal/modes.json`), not in the shared project files, and `agboard mode` and `agboard progress` read it without a server. See [Sleep mode](../concepts/agents.md#sleep-mode).

While the project sleeps the table also carries `modeSource` (`manual` or `schedule`) and, when the daily window holds it asleep, `modeUntil` (when the window ends, UTC). All three are absent for sparring. The window and how a manual mode overrides it are in [Sleep mode](../concepts/agents.md#sleep-mode).

## Hook output

`agboard hook --agent claude|codex` writes JSON for the agent:

```json
{ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": "AGBOARD_PROGRESS\n{…}" } }
```

- `additionalContext` is `AGBOARD_PROGRESS` followed by the table above, or `AGBOARD_ERROR` followed by a body with a `code` and a reason, and a reminder not to make board-dependent changes.
- **Notes.** When a person sent notes to cards that the session's agent is running and no live message reached the session, the hook adds `AGBOARD_NOTES` and a JSON body after the table (or alone, when the table has nothing new): `{"notes": [{"id", "taskId", "text", "attachments"}], "instruction"}`, oldest first, with `attachments` holding the paths of the images sent with a note. The notes are those of the session's own cards when the board started it for cards. Each note is marked delivered with way `hook` when it is added, so it is shown once; a note delivered another way, a note for a card that is not running, and a session with no connection add nothing. The agent acknowledges a note with `agboard message ack`.
- **New tasks that could not be loaded.** In a chat approved as an orchestrator of the project, the hook adds `AGBOARD_TASK_LOAD_ERRORS` and a JSON body after the table (or alone, when the table has nothing new): `{"tasks": [{"taskId", "path", "causes": [{"file", "field", "reason"}]}], "instruction"}`. Each entry is a task folder that another program placed in the project and that is not on the board: its `task.json` is invalid, or its `TASK.md` has no valid acceptance condition (see [New task folders](../concepts/saving-and-recovery.md#new-task-folders)). `path` and `file` are relative to the project folder, and the file contents are never included. Each cause is told once to a connection; a folder changed in the last 3 seconds waits for a later hook, in case it is still being written. A chat that is not approved, an ended connection, and another project's chat get nothing. This is separate from `AGBOARD_ERROR`, which says the whole table could not be made.
- `AGBOARD_ERROR` codes: `bound_project_missing`, `project_not_found`, `board_unavailable`, `context_too_large`, `invalid_hook_input` (bad JSON, or a `cwd` that is not a string or not absolute), and `hook_cwd_unavailable` (the `cwd` does not exist or cannot be read). `folder_unbound` is no longer a hook output.
- **Notice.** At SessionStart the hook adds `AGBOARD_NOTICE` and a plain sentence after the table when the installed plugin differs from the one this `agboard` ships: either that the update started in the background and applies from the next session, or that the automatic update did not complete and the user should run `agboard update`. See [Automatic plugin update](../concepts/agents.md#automatic-plugin-update). The notice is the whole output when the folder is unbound.
- **Connection.** The hook output holds no secret. A session the board starts receives its connection in the environment variable `AGBOARD_CONNECTION_SECRET`, which `agboard` commands read; it never appears in the table, the notes, or the run log.
- **Silent skip.** When the bindings are valid, the `cwd` is readable, and no binding matches, the hook writes nothing to stdout or stderr and exits 0, so a Global Hook does not disturb work in folders with no project. See [Hook skip and errors](../concepts/agents.md#hook-skip-and-errors).
- **Stop.** On the Stop event the hook writes nothing, or once `{ "decision": "block", "reason": "..." }` when a rule gives a checklist item at the end of the turn (a question not on the board, an unrecorded result). The reason is a checklist: confirmed violations under `Found:` as `- NG: ...`, and items for the agent to judge under `Check:` as `- [ ] ...`. See [Stop](../concepts/agents.md). The checklist and every item are written in the project's language (`locale`): Japanese with `"ja"`, English otherwise. In Japanese the two headings read `見つかったこと:` and `確認すること:`; the `NG:` and `[ ]` marks and every command stay as they are.
- When it adds a table, the hook also starts the server in the background if none runs. Its output does not change, and failures are left in `serve.log`.
- Limits: 256 KiB for the table, 10 seconds per run. The input is read whatever its size; only `hook_event_name` and `cwd` are used. Over the limit, the hook reports `context_too_large`; it never truncates and calls it a success.

## Snapshot

`agboard snapshot --json` returns the project snapshot: `fetchedAt`, `project`, `version`, `cursor`, `epics`, `tasks` (each with full history), `nextTaskId`, and `problems`.

## Open

`agboard open --json` starts the server when none runs (unless `AGBOARD_AUTOSTART=0`), opens the board of the bound or named project, and prints one object:

```json
{"url":"http://127.0.0.1:7420/?project=<id>","projectId":"<id>","opened":true}
```

`opened` is `false` with `--print`, and when the browser may not be opened; then `notice` says why, for example `"AGBOARD_OPEN_BROWSER=0 turns opening the browser off."`. A server that cannot be reached is `board_unavailable`, and a program that cannot be started is `browser_open_failed`. See [Error codes](./errors.md#server-and-waiting).

## Remote

`agboard --project <name> show remote --json` asks the running server for the ngrok connection and prints one object when it is `ready`. The saved settings are in the same object:

```json
{"status":"ready","url":"https://<name>.ngrok-free.app/?project=<id>","entrance":"https://<name>.ngrok-free.app","passcode":"2418","project":{"id":"<id>","name":"<name>"},"enabled":true,"domain":"example.ngrok-free.dev","tokenSaved":true,"keychainAvailable":true}
```

`url` opens the board of the named project, and `entrance` is the address without a project. A named project that does not exist is `project_not_found`. `show <id>` still shows a task; `remote` is the one word that `show` takes in place of a task ID.

Anything else prints nothing on standard output and exits 1 with `remote_unavailable`: no server is running, or the connection is not `ready`. The error carries no address and no passcode. The server answers this only on its local address, so the passcode reaches the person at this computer and never passes through the tunnel. See [Error codes](./errors.md#server-and-waiting).

Without `--project`, `agboard show remote --json` never fails because the connection is down, and prints no passcode and no project address:

```json
{"enabled":true,"domain":"example.ngrok-free.dev","tokenSaved":false,"keychainAvailable":true,"status":"ready","entrance":"https://<name>.ngrok-free.dev"}
```

`status` is `no_server` when no server runs and `unknown` when the server did not answer; otherwise it is the state of the connection (`ready`, `disabled`, `starting`, `reconnecting`, `failed`, and so on). `entrance` is the address only while the connection is `ready`, else `null`. The ngrok token is never in the output; `tokenSaved` says whether the OS keychain holds one.

`agboard setup remote --domain … --enabled … --token-stdin --json` prints the saved settings in the same four fields (`enabled`, `domain`, `tokenSaved`, `keychainAvailable`), with `saved: true` and a `note` that says the settings apply the next time the connection starts. When the save sets the Tailscale provider it also carries a `tailscale` object, `{ "status": "ready" | "not_installed" | "not_logged_in" | "https_disabled", "domain": string | null }`, from a check that is advice only and never fails the save.

## message events

`agboard message ask --actor ai --questions-json <json|-> [--task <id>]…` takes:

```json
{
  "questions": [
    {
      "body": "Should existing records be deleted or kept?",
      "choices": [
        { "id": "delete", "label": "Delete them and start clean" },
        { "id": "keep", "label": "Keep them and migrate" }
      ],
      "recommendedChoiceId": "keep",
      "tasks": [12]
    }
  ]
}
```

- `questions`: 1 to 20 items, and each becomes its own question file (`Q-<n>`). Each has a `body` (Markdown, 1 to 5,000 characters).
- Optional per question: `choices` (2 to 10 items; each choice `id` is 1 to 64 characters of `[A-Za-z0-9_-]` and unique in the question, and each `label` is 1 to 200 characters), `recommendedChoiceId` (one of the choices), `images`, and `tasks`, the IDs of tasks that refer to that question. A `--task` task refers to every question. A question without `choices` is answered with text. Unknown fields are refused.
- `images` is a list of image file paths that the CLI reads and stores as `qa/Q-<n>/attachments/<file name>`, checked like the images of a request: PNG, JPEG, WebP, or GIF, at most 20 files and 50 MiB in all, with unique plain names. The body shows one as `![](attachments/<file name>)`. One bad image fails the whole command with nothing saved. The output does not list the images; the body is the reference.
- `--timeout` is 1 to 86,400 seconds, or `none` (default 600). `--heartbeat` is 10 to 600 seconds (default 60). `message wait Q-<n> [Q-<n>]…` takes the same two options.

With `--json`, `message ask` and `message wait` write one JSON object per line. Each has a `type`:

| `type` | Fields | When |
| --- | --- | --- |
| `registered` | `questions` (`id`, `kind`: `decision` or `notice`), `resumed` | First. `resumed` is `true` for `message wait`. With `--no-wait` it is the only line, and the command exits 0. |
| `held` | `questions` (`id`) | Only line, instead of `registered`, when the project is in sleep mode: the questions are stored as held, nothing reaches the person, and the command exits 0 at once (also for `message wait` on a held question). The questions are delivered when sleep ends; withdraw one with `message withdraw`. |
| `waiting` | `ids`, `elapsed`, `remaining` (`null` without a timeout), `answered`, `total` | Every `--heartbeat` seconds. It comes from a timer and never reads the board. |
| `answered` | `ids`, `answers` (`id`, `choiceId`, `choiceLabel`, `text`, `images`, `imagePaths`, `via`, `at`) | Last, once no question is open. Exit 0. |
| `timeout` | `ids`, `answered`, `total` | Last, when `--timeout` passes first. The questions stay open. Exit 5. |
| `withdrawn` | `ids` (the withdrawn questions), `answers` | Last, when no question is open any more and some were withdrawn. Exit 6. |
| `error` | `error` (`code`, `message`, `reason`) | Last, when waiting fails, for example with `board_unavailable`. |

A waiting `message ask` checks the server before it saves anything. `--no-wait` saves without the server.

The other `message` commands print one JSON object with `--json`:

| Command | Output |
| --- | --- |
| `message answer` | `{questions}`: the recorded questions, as the board's answer route returns them. A missing server is `board_unavailable`. When a question already has a reply, the error output adds `questions` with the recorded reply. |
| `message ls` | `{messages}`: questions and requests together. |
| `message show` | `{question}` or `{request}`. |
| `message send` | `{request}`. A request with `--task` carries `targetTaskId` and `delivery` (`state`, `way`, `deliveredAt`, `acknowledgedAt`); without a target both are `null`. |
| `message ack` | `{request, changed}`: the acknowledged note, and whether anything was written (`false` when it was already acknowledged). The text output is `Acknowledged note Q-12.` |
| `message accept` | `{request}` for a request, `{question}` for an answered question. The text output for a question is `Accepted the answer of Q-12.` |
| `message withdraw` | `{question}` or `{request}`, whichever was withdrawn. |

A question has `id`, `type`, `from`, `to`, `body`, `tasks`, `choices`, `recommendedChoiceId`, `reply` (`choiceId`, `choiceLabel`, `text`, `images`, `imagePaths`, `via`, `at`, `acceptedAt`, or `null`), `status`, `referencedBy`, `createdAt`, `withdrawnAt`, and `urgent` (the reason given with `message ask --urgent`, or `null`), `notice` (`true` for a question that needs no answer; see [Notices](../concepts/history-and-decisions.md#notices)), `requestId` (the request whose planning session asked it; left out otherwise), and, on an orchestrator approval request, `approval` (`tool`, `workingFolder`, `sessionLabel`, `phrase`, `expiresAt`). `images` lists the file names of the pictures the person attached to the answer, and `imagePaths` their absolute paths, which an agent can open. `imagePaths` appears only in CLI output and the progress table, never on the board's routes, and the text output of `message show`, `message ask`, and `message wait` prints one `Image: <path>` line for each picture. In a reply, `acceptedAt` is always present: `null` until an agent takes the answer in, then a timestamp. `message show` prints an `Accepted at …` line for an accepted answer. A request has `id`, `type`, `from`, `to`, `body`, `status`, `targetTaskId` (the card it is a note for, or `null`), `delivery` (`null` without a target; otherwise `state`, `way`, `deliveredAt`, `acknowledgedAt`), `plan` (the planning session of a request with no card: `state`, `endedAt`, `cards`, `epicId`, `failure`; left out otherwise), `agentId` (the agent chosen to plan it; left out otherwise), `acceptedAt`, `withdrawnAt`, and `createdAt`. The statuses are described in [Messages](./files.md#messages).

`message ask` and `message wait` accept the answers they return when the wait ends because the questions were answered or withdrawn; a timeout accepts nothing. An answer an agent records for a person from the chat (`message answer --via chat`) is written already accepted. So `message accept` is needed only for an answer the agent saw through the hook or the progress table.

## orchestrate events

`agboard orchestrate request` asks the user to approve the chat it runs in (see [The orchestrator connection](../concepts/agents.md#orchestrator-connection)) and, with `--json`, writes one JSON object per line, each with a `type`. It waits like `message wait`, up to the life of the request: 10 minutes.

| `type` | Fields | When |
| --- | --- | --- |
| `requested` | `id` (`Q-<n>`), `phrase`, `resumed`, `expiresInSeconds` | First. `phrase` is the match phrase the user compares with the one on the board; nothing is typed anywhere. With `--no-wait` it is the only line, and the command exits 0. |
| `waiting` | `id`, `elapsed`, `remaining` | Every `--heartbeat` seconds. |
| `approved` | `id`, `connected` | Last. The user approved it; `connected` says whether this chat's connection is active. Exit 0. |
| `denied` | `id` | Last. The user denied it. Exit 7. |
| `withdrawn` | `id` | Last. The request was withdrawn. Exit 6. |
| `expired` | `id` | Last. Nobody answered in 10 minutes; the request is withdrawn. Exit 5. |
| `timeout` | `id` | Last, when `--timeout` passes first. The request stays open. Exit 5. |
| `error` | `error` (`code`, `message`, `reason`) | Last, when the request is refused (`orchestrator_refused`) or the wait fails. |

`orchestrate status` prints `{session, request, connection}` (each `null` when there is none), and `orchestrate end` prints `{withdrawn, ended}`. `run`, `stop`, `rm`, `assign`, and `send` print what the board route they call answers.

## Sample cards of the first-run guide

The progress table and the hook output leave out the cards that carry an `onboardingSample` identity, whatever their lane or state. See [agent integration](../concepts/agents.md#sample-cards-of-the-first-run-guide).
## Run log events

A run's conversation is shown from `LogEvent` values, a provider-neutral JSON model in `src/system/run_log/`. `normalize_acp` turns one line of the ACP conversation in `agboard-logs/attempt-N.jsonl` into events, and `normalize_claude` and the Codex reader keep turning the lines of older runs (Claude Code's stream-json, Codex's app-server and `exec --json` output) into the same events, so those runs still show, and a `Normalizer` numbers them so that `seq` depends only on the lines read so far, never on how the file was chunked. Lines that are malformed, partial, or not understood give no events.

```json
{ "seq": 3, "ts": "2026-11-29T17:54:52.000Z", "kind": "tool_call",
  "tool": { "id": "toolu_01", "name": "Bash", "input": "ls -la", "inputTruncated": false } }
```

Only the fields of the `kind` are present.

| `kind` | Fields | Source line |
| --- | --- | --- |
| `assistant_text` | `text` | An assistant `text` block. |
| `tool_call` | `tool`: `id`, `name`, `input`, `inputTruncated` | An assistant `tool_use` block. `input` is the command or the file path; otherwise the input JSON. It is cut at 2 KB. |
| `tool_result` | `result`: `toolId`, `output`, `truncated`, `totalBytes`, `isError` | A user `tool_result` block. `output` is cut at 8 KB; `totalBytes` is the full size. |
| `status` | `status`: `started`, `ended`, `error`, `turn_started`, `turn_ended`; `detail` | `init` gives `started`. The final `result` gives `ended`, or `error` when it failed, with `terminal_reason` as `detail`. |
| `user_note` | `text`; `noteId`, `noteWay` | A user message that is plain text, or a note a person sent to the run, read from `attempt-N.notes.jsonl`. A note carries `noteId` (its id in the card's note list; absent for a plan's or an epic's note) and `noteWay` (`live` when it was typed into the live session, `resume` or `brief` when it started the next run). |

Hook and task notices, token counts, rate limit events, partial stream deltas, and thinking blocks are dropped. `ts` is present when the source line has a timestamp.

The lines the board writes itself follow the board's saved language (`saved_lang` in `src/foundation/lang.rs`: Japanese for `ja`, English otherwise). The notices the ACP client adds to the attempt's file (which permissions apply, a denial, the turn about denials, a usage limit with the time the run starts again, a request to sign in, a provider registered with an argument that approves everything, and a run stopped on a denial) are written in the language saved when the run started. A Japanese usage limit gives the time in this machine's time zone instead of UTC. The seeding lines of a new worktree are kept with the worktree in the language saved when it was prepared. The heading of the worktree setup event and the note on a line over 1 MB are added when the log is read, in the language saved then. What the agent is told stays in English, and what a provider, `cp`, or the setup command printed keeps its own text, as does the reason a sandbox probe gives for falling back.
