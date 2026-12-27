# Hook and progress output

The JSON that agents receive. The pieces are explained in [Agent integration](../concepts/agents.md). Task and epic fields are described in [Shared files](./files.md#task-records-and-snapshots).

## Progress table

`agboard progress --json` and the hook return the same table. The table has this shape:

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

- Only Todo and Doing tasks appear. Tasks are grouped by epic in `waves` order; tasks without an epic are in `unassigned`.
- Each task carries `plannedVersion`, the version it is planned for; the field is left out when the task has none. `progress --version VERSION`, `--release-version`, or `--unplanned` (not the hook) narrows `epics`, `unassigned`, `nextTasks`, `finalResultMissing`, and `done` to the tasks of one version. The filter only hides: readiness is decided on the whole board first, so `nextTasks` never gains a task because its blockers are hidden, and it holds the first three ready tasks the filter keeps. An epic with no remaining task is dropped; `epicsToClose` and `reminders` are not narrowed.
- `agentStatus` is the run state the agent last reported with `agboard state` (`idle`, `running`, or `paused`). The board stores it as reported and never derives it. Moving a task to Todo or Done resets it to `idle`.
- `nextTasks` is always present and holds at most three AI tasks to pick up now: `{ "id", "title", "epicId", "taskPath", "agentStatus", "why" }`. `epicId` is `null` for a task without an epic.
- `why` is a stable value:
  - `stalled`: a Running AI task in Doing with no history entry for 30 minutes (`STALE_RUNNING_MINUTES`).
  - `resume`: a Doing task that is Idle or Paused.
  - `next_in_epic`: an Idle Todo task.
- Stalled tasks come first, then the other Doing tasks, then Todo. Within each group the order is the progress table's: epics in table order, each epic's `waves` order, and tasks without an epic last.
- Backlog tasks, a person's drafts, Running tasks that are not stalled, human-owned tasks, and Done or archived tasks are never listed in `nextTasks`; the array is empty when none qualifies. A Todo task is not listed while a non-archived task of an earlier wave of its epic is not Done; the tasks of one wave are listed together. The cards of the `BUG` and `ENHANCEMENT` epics keep no order and are never held back. Other dependencies between tasks are prose in `EPIC.md` and are not evaluated, so an agent reads the epic document before starting one.
- With `--include-done COUNT` (on `progress` and `hook`), the table also has a `done` array: the `COUNT` most recently completed tasks, newest first, limited to epics that still have a Todo or Doing task. Without the option the field is absent.
- When an AI task has at least one acceptance condition, all of them done, and no `--final` result, the table has a `finalResultMissing` array in ID order, at most five entries: `{"id":21,"title":"…","taskPath":"…/tasks/21/TASK.md"}`. A Backlog task is never a candidate. A task is listed while it is still in Todo or Doing, and for 24 hours after its lane changed to Done, which covers automatic Done happening before the agent writes the result. Drafts, human tasks, archived tasks, and tasks with invalid conditions are never listed. The agent records `result add --final` for each entry, and recording it removes the entry. Nothing is blocked or delayed: automatic Done does not wait for the result. Without such a task the field is absent.
- `epicsToClose` lists epics (other than `BUG` and `ENHANCEMENT`) whose unarchived tasks are all Done and whose `EPIC.md` body still has an unchecked `- [ ]`, in ID order: `[{"id":"SPEC-MIGRATION","name":"…","documentPath":"…/epics/SPEC-MIGRATION/EPIC.md"}]`. It is left out when none qualifies.
- A running AI task carries `lastActivityAt`, the time of its latest history entry or, when it has none, of its last run-state change: `{"id":98,…,"agentStatus":"running","lastActivityAt":"2026-11-20T03:12:00Z"}`. An AI task in Doing with a `--final` result carries `"hasFinalResult": true`. Both are left out otherwise. The `stale-running` and `conditions` rules read them.
- An AI task in Todo or Doing that has [result plans](./files.md#result-plans) not yet delivered carries `resultPlans`: `[{"id":"RP-2","content":"The working endpoint","condition":"When the endpoint answers its first request","final":false}]`. It lists only the plans with no saved result (`deliveredResultVersion` null in `show`), in plan order, with `content` and `condition` cut to 300 characters; `show` has the full text.
  - Delivering one with `result add <id> --plan RP-<n>` removes it from the next table, so the remaining plans are the ones still to deliver. An agent that resumes from another session reads the same list from a fresh `progress` or the hook, with no extra command.
  - The field is left out when nothing is undelivered, for a task with no plans or unreadable plans, and for human, Backlog, Done, and archived tasks.
  - The text form of `progress` prints one `undelivered RP-n: … - deliver when: …` line under the task. The skills (`planning`, `results`, `work-loop`) tell the agent to read the field when it starts or resumes.
- `reminders` lists what the [nudge rules](../concepts/agents.md#nudge-rules) that read only this table found: `[{"rule":"final-result","kind":"definite","text":"Task #21 has all conditions met but no final result: record agboard result add 21 --final ...","taskId":21}]`. `rule` is the rule's id. `kind` is `definite` for a violation the rule verified and `check` for something the agent should judge. `text` is the reminder. `taskId` and `epicId` appear only when the reminder is about one. The entries follow the registry order. The hook attaches the table during work, so the reminders reach the agent without a command. Without a reminder the field is absent.
- There are no bodies and no history. Agents read the `documentPath` and `taskPath` files they need.
- `cursor` names the project and its content version, `f1:<ProjectId>:<version>`.
- `locale` is the language saved in the board's settings (`"ja"` or `"en"`), and it is the required language of everything an agent writes onto the board: titles, bodies, acceptance conditions, epics, history reasons, and results. It overrides the conversation language and the language of the task body; chat replies keep following the user's language.
  - It is read from the `preferences` row of `agboard.db` without the server on every call, so a change applies to the next write.
  - It is absent only when no language is saved or the row is missing or invalid; then an agent uses the user's conversation language.
  - When it is present, the CLI refuses new agent text in the other language with `content_language_mismatch` (see [Errors](./errors.md)). The text form of `agboard progress` does not show it.
- The paths appear only in local CLI and hook output, never in remote JSON.

## Hook output

`agboard hook --agent claude|codex` writes JSON for the agent:

```json
{ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": "AGBOARD_PROGRESS\n{…}" } }
```

- **Events.** The plugin runs the hook on SessionStart (`startup`, `resume`, `clear`, `compact`) and PostToolUse; Claude Code also runs it on PostToolUseFailure. Any other event gives no output. The hook adds context only and never blocks.
- **Content.** `additionalContext` is `AGBOARD_PROGRESS` followed by the table above, or `AGBOARD_ERROR` followed by a body with a `code` and a reason, and a reminder not to make board-dependent changes. An [inventory reminder](#inventory-reminder) may follow the table.
- **Only news.** At SessionStart the hook always adds the table. After that, in a session with an ID, it adds the table only when the board's content version changed or a reminder appeared that the session has not been shown; otherwise it writes nothing. The state is kept per session in the data area and pruned after 7 days.
- **Error codes.** `AGBOARD_ERROR` codes: `bound_project_missing`, `project_not_found`, `board_unavailable`, `context_too_large`, `invalid_hook_input` (bad JSON, or a `cwd` that is not a string or not absolute), and `hook_cwd_unavailable` (the `cwd` does not exist or cannot be read).
- **Notice.** At SessionStart the hook adds `AGBOARD_NOTICE` and a plain sentence after the table when the installed plugin differs from the one this `agboard` ships: either that the update started in the background and applies from the next session, or that the automatic update did not complete and the user should run `agboard update`. See [Automatic plugin update](../concepts/agents.md#automatic-plugin-update). The notice is the whole output when the folder is unbound.
- **No secrets.** The hook output holds no secret.
- **Silent skip.** When the bindings are valid, the `cwd` is readable, and no binding matches, the hook writes nothing to stdout or stderr and exits 0, so a Global Hook does not disturb work in folders with no project. See [Hook skip and errors](../concepts/agents.md#hook-skip-and-errors).
- **Server start.** When it adds a table, the hook also starts the server in the background if none runs. Its output does not change, and failures are left in `serve.log`.
- **Limits.** 256 KiB for the table, 10 seconds per run. The input is read whatever its size; only `hook_event_name`, `cwd`, and `session_id` are used. Over the limit, the hook reports `context_too_large`; it never truncates and calls it a success.

### Inventory reminder {#inventory-reminder}

On PostToolUse (and Claude Code's PostToolUseFailure), when the project has tasks in Doing and at least 30 minutes have passed since its last inventory, the hook adds an `AGBOARD_INVENTORY` block after the table, or alone when the table has no news. It is plain text, not JSON:

```text
AGBOARD_INVENTORY
At least 30 minutes have passed since the last inventory of the project "demo". Do not stop or change your current work for this. At your next natural pause, take stock of every task in progress and update the board in one call:
- #12 Add the export button
- #15 Write the release notes
Read them with `agboard --project "demo" ls --json`, then send the updates as JSON on standard input to `agboard --project "demo" inventory --file -` (for example {"items":[{"id":12,"lane":"done","history":"Merged."}]}). Include a task with only a history note when nothing else changed.
```

- The list holds every task in Doing, as `- #<id> <title>`, whatever its assignee and whether or not a release version is set. The project name is quoted as a JSON string.
- Hooks run on agent events, not on a clock, so the reminder comes with the first tool use after the 30 minutes have passed (`EVERY_SECONDS` in `src/agent/inventory.rs`). SessionStart never brings it.
- The time of the last inventory is one row per project in `app_hook_sessions` (key `inventory:<project-id>`), shared by every session, so two chats working at the same time are not both asked. The first time a project is seen only starts the clock.
- `agboard inventory` restarts the 30 minutes. If the row cannot be read or written, no reminder is added.
- How an agent sends the updates is in [Planned tasks and inventory](../../guide/delegate/inventory.md).

## Snapshot

`agboard snapshot --json` returns the project snapshot: `fetchedAt`, `project`, `version`, `cursor`, `epics`, `tasks` (each with full history), `nextTaskId`, and `problems`.

## Open

`agboard open --json` starts the server when none runs (unless `AGBOARD_AUTOSTART=0`), opens the board of the bound or named project, and prints one object:

```json
{"url":"http://127.0.0.1:7461/?project=<id>","projectId":"<id>","opened":true}
```

`opened` is `false` with `--print`, and when the browser may not be opened; then `notice` says why, for example `"AGBOARD_OPEN_BROWSER=0 turns opening the browser off."`. A server that cannot be reached is `board_unavailable`, and a program that cannot be started is `browser_open_failed`. See [Error codes](./errors.md#server-hooks-and-specs).

## Remote

`agboard --project <name> show remote --json` asks the running server for the remote (Tailscale) connection and prints one object when it is `ready`. The saved settings are in the same object:

```json
{"status":"ready","url":"https://<machine>.<tailnet>.ts.net/?project=<id>","entrance":"https://<machine>.<tailnet>.ts.net","passcode":"2418","project":{"id":"<id>","name":"<name>"},"enabled":true,"provider":"tailscale"}
```

`url` opens the board of the named project, and `entrance` is the address without a project. A named project that does not exist is `project_not_found`. `show <id>` still shows a task; `remote` is the one word that `show` takes in place of a task ID.

Anything else prints nothing on standard output and exits 1 with `remote_unavailable`: no server is running, or the connection is not `ready`. The error carries no address and no passcode. The server answers this only on its local address, so the passcode reaches the person at this computer and never passes through the remote entrance. See [Error codes](./errors.md#server-hooks-and-specs).

Without `--project`, `agboard show remote --json` never fails because the connection is down, and prints no passcode and no project address:

```json
{"enabled":true,"provider":"tailscale","status":"ready","entrance":"https://<machine>.<tailnet>.ts.net"}
```

`status` is `no_server` when no server runs and `unknown` when the server did not answer; otherwise it is the state of the connection (`disabled`, `needs_config`, `starting`, `ready`, `reconnecting`, `failed`, or `stopping`). `entrance` is the address only while the connection is `ready`, else `null`.

`agboard setup remote --enabled true --json` prints the saved settings (`enabled`, `provider`), with `saved: true` and a `note` that says the settings apply the next time the connection starts. When it turns the connection on it also carries a `tailscale` object, `{ "status": "ready" | "not_installed" | "not_logged_in" | "https_disabled", "domain": string | null }`, from a check that is advice only and never fails the save.

## Sample cards of the first-run guide

The progress table and the hook output leave out the cards that carry an `onboardingSample` identity, whatever their lane or state. See [agent integration](../concepts/agents.md#sample-cards-of-the-first-run-guide).
