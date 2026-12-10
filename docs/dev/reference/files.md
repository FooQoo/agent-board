# Shared files

Every file Agent Board stores, with its fields and an example. For how the files are used, see [Tasks and states](../concepts/tasks-and-states.md) and [Saving and recovery](../concepts/saving-and-recovery.md).

## Tasks

A task is one unit of work on the board. A task's state is one row of the `board_tasks` table in `agboard.db` (see [Task records](#task-records)); its body, acceptance conditions, and history live in `TASK.md`.

| Field | Rule |
| --- | --- |
| `id` | Positive integer, unique on the board, equal to the folder name. |
| `title` | 1 to 100 characters after trimming, one line. |
| `description` | The whole `TASK.md`, frontmatter included. Only the body counts toward its 50,000-character limit. CRLF is normalized to LF. |
| `body` | `description` without frontmatter: GitHub Flavored Markdown with no required headings. The task template recommends `Background`, `What to do`, `Approach`, and `Verification results` headings, but nothing validates them. |
| `resultPlans`, `resultPlansError` | The planned results from frontmatter (empty when invalid), and whether `resultPlans` is invalid. See [Result plans](#result-plans). |
| `acceptance`, `acceptanceError` | The acceptance items from frontmatter (empty when invalid), and whether `acceptance` or the YAML syntax is invalid. |
| `assignee` | `ai` or `human`. Set at creation and fixed afterwards. |
| `epicId` | An EPIC-ID in the same project, or `null`. |
| `taskStatus` | The lane: `backlog`, `todo`, `doing`, or `done`. The Backlog holds settled plans that must not be started yet; a card goes to Todo only by a send, from a person or from an agent the user told to. |
| `position` | Positive integer, unique among unarchived tasks in the same lane. |
| `agentStatus` | The AI run state: `idle`, `running`, or `paused`. Any other value, `ran` and `awaiting_answer` included, makes the task record invalid. `running` and `paused` appear only on an AI task in Doing; every other task holds `idle`. Waiting for a person is not a run state; it is the derived `awaitingAnswer` flag (see [Messages](../concepts/history-and-decisions.md#messages)). |
| `draft` | `null` or `"human"`. `human` is a draft a person is writing in the browser, an edit lock. Files of earlier versions hold `isDraft`: `true` reads as `human` and `false` as `null`; writing uses `draft` only. For an epic, the CLI `epic edit` refuses a `human` draft with `epic_is_draft`. |
| `questions` | In `TASK.md` frontmatter: the IDs of the project questions the task refers to, such as `[Q-12, Q-15]`. Omitted, `null`, and empty all mean none; duplicates are rejected. |
| `plannedVersion` | In `TASK.md` frontmatter: the version the task is planned for, such as `v1.8.0`. Absent means unplanned. See [Planned versions](#planned-versions). |
| `requestAnswers` | Answers recorded by earlier versions of Agent Board, kept as a record. Nothing adds to it. |
| `archivedAt` | `null`, or the archive time. |
| `attachments` | ID, name, size, MIME type, and creation time of each image. |
| `results` | The results delivered to the requester, oldest first (`[]` when none). See [Results](#results). |
| `simpleRequest` | Legacy optional metadata `{requestId, payloadHash}` from older short-request submissions. New tasks do not write or use it. |
| `createdAt`, `updatedAt` | Creation time; when read, the later of the record's `updatedAt` and the `TASK.md` modification time. |
| `agentStatusChangedAt`, `taskStatusChangedAt` | Last run-state change and last real lane change. Body edits, progress records, and same-lane operations do not change `taskStatusChangedAt`. |
| `history` | Read from `TASK.md`; stored and returned oldest first. |

Lengths are counted in Unicode scalar values. The `assignee` (who owns the task) is different from the `actor` (who performs an operation). The actor decides permissions and is never stored in history.

## Files on disk

The data area is `.agent-board/` in the home directory on every OS, or a non-empty `AGBOARD_HOME`. If the home directory cannot be resolved, the command fails instead of using the working folder.

```text
<data-root>/
  shared/
    workspace.json
    projects/
      <project-id>/
        README.md
        docs/<any folders>/<name>.md
        epics/<EPIC-ID>/{EPIC.md, assets/<attachment-id>.<ext>}
        tasks/<task-id>/{TASK.md, assets/<attachment-id>.<ext>}
        qa/Q-<n>/attachments/<name>
  agboard.db
  agboard.db.objects/
  agboard-logs/attempt-<attempt-id>.{jsonl,err,notes.jsonl}
  worktrees/<card worktree>/
  agent-policy.json
  serve.json
  cli-secret
  serve.log
  lifecycle.lock
  autostart.lock
  autostart.paused
  .internal/monitor-connection.lock
```

- JSON is UTF-8, camelCase, two-space indented, with one trailing newline. Unknown fields are rejected.
- `workspace.json` is `{"format":"agboard-files","formatVersion":2}`. Version 2 marks a data area whose projects keep their row in the database; a `workspace.json` of version 1 is `format_unsupported` and is not converted. A task record has `formatVersion: 3` (see [Agents and connections](#agents-and-connections)); an epic's record that uses the Backlog has `formatVersion: 2` and the records of other epics stay at `formatVersion: 1`, and both are read. Any other version is rejected with `format_unsupported`, reported, and left untouched. An earlier version of `agboard` cannot read a version-2 file. Old AI drafts are converted once, automatically (see [Saving and recovery](../concepts/saving-and-recovery.md#format-versions-and-the-draft-mark)).
- Names starting with `.` are not source files. `README.md` describes the folder and its editing rules; the product writes it at creation.
- Images live in the owner's `assets/`. Bodies reference images as `assets/<attachment-id>.<ext>` (or the older `attachment:<id>`). Images are PNG, JPEG, WebP, or GIF; at most 10 MiB each, 20 per owner, and 50 MiB in total.
- The `app_hook_sessions` table of `agboard.db` keeps what the agent hook delivered to each session: one row per session key, whose `doc` is `{version, reminders, nextTaskSent}` (the last board `version`, the keys of the reminders shown, and the tasks the Stop hook asked to start) and whose `seen_at` is the Unix time in seconds of its last write. A session start prunes the rows not written for seven days. A data area that has no `agboard.db` yet keeps no hook state. The table is machine-local.
- `serve.json` is machine-local. It tells the CLI where to notify and where the question wait connects; it never holds a token. `agboard stop` finds the server through it.
- `cli-secret` holds the running server's secret for the `agboard` command, mode 0600. The server writes it at start and removes it when it stops; `message send --plan` and `message answer` send it in `X-Agboard-Cli` (see [Writes from the agboard command](../concepts/security.md#writes-from-the-agboard-command)). It is machine-local.
- `<data folder>/agboard-logs/attempt-<attempt-id>.jsonl` and `.err` are the standard output and the standard error of one provider process the board started for a run (a card's, an epic's, or a request's planning run). `attempt-<attempt-id>.notes.jsonl` holds the notes a person sent to the run: those the board typed into that live session, and those that started the next run, which are written at the end of the run before it. The child writes to these files, not to a pipe, so it can outlive the server (a pipe breaks when the server exits, and Codex loses its answer at the next write). The server follows the `.jsonl` file while the child runs to read the session id, rate-limit notices, and denied tools, and reads it again after a restart. The files are plain provider output and never hold the connection secret, which travels in the child's environment only. They are machine-local and are not removed automatically, with one exception: an attempt id is a database row id and can be given out again, so a new attempt removes the three files an earlier attempt left under its id before its launch starts. Otherwise an attempt that fails before its session starts, which writes no log, would show the old run's output as its own. The run log of a card reads them again, also after the card is done (see [Run log events](./agent-output.md#run-log-events)).
- `<data folder>/agboard.db` is the database of the engine that runs work; see [The runtime database](#runtime-database). `agboard.db.objects/` beside it holds the documents the database refers to by hash.
- `<data folder>/worktrees/` holds one git worktree per card or epic run that the board created. The rows that describe them are in `board_worktrees`, which is also what binds each worktree to its project (see [Folder bindings](#folder-bindings)).
- The `providers` row of `app_documents` in `agboard.db` registers external ACP providers: a JSON array of objects with `id`, `label`, `command`, `args`, `env`, and optionally `resume`, `planning`, and `cwdArg`, kept as it was written. `agboard provider add`, `rm`, `ls`, and `test` are the way to edit it, and it is read again at each request. A row that is not a JSON array is reported and never overwritten. `GET /api/providers` lists the providers without the command, arguments, or variables. A provider's tool name in an agent is `external:<id>`. `<data folder>/agent-policy.json` is optional and is merged over the built-in rules of what an execution session may run, write, and reach: `deny`, `allow`, `allowWrite`, `allowedDomains`, `sandbox`, `allowScriptRunners`, `publish`, `codexPublish`, `codexSubagents`, and `autoRecovery` (`false` turns automatic recovery off). A file that cannot be read as these fields is skipped and the defaults stay.
- The `modes` row of `app_documents` in `agboard.db` holds each project's sleep mode and schedule (see [Sleep mode](../concepts/agents.md#sleep-mode)). A change reads and replaces the row in one transaction.

  ```json
  {"pid":41235,"port":7420,"started_at":"2026-11-14T03:00:00Z","mode":"auto","idleTimeoutSeconds":1800}
  ```

  `mode` is `auto` for a server a command started and `manual` for `serve` and `serve -d`; a file without it is read as `manual`. `idleTimeoutSeconds` is present only for an automatic server.
- `serve.log` is the output of a server started in the background, by `serve -d` or by a command (owner-only, replaced at every start). An automatic server writes there why it took another port and when it stopped.
- `autostart.lock` orders commands that start the server at the same time. `autostart.paused` is left by `agboard stop` so that the hook does not start the server again; a command that waits, `serve`, or `serve -d` removes it. See [Server and web UI](../concepts/server-and-ui.md#starting-and-stopping-serve).

`docs/` holds the project's own Markdown documents, which the Docs dialog reads (see [Project docs](#project-docs)).

A project's identity and counters are not a file: they are its row in the `board_projects` table of `agboard.db`, with `id`, `name` (unique, so two projects never share a name), `created_at`, `next_task_id`, `next_question_id`, `default_epics_seeded`, and `release_version` (see [Planned versions](#planned-versions)). `next_question_id` is the number of the next question. `default_epics_seeded` is `1` once the project has been offered the default epics `BUG` and `ENHANCEMENT`; it is written once, so a default epic that was deleted is not created again. Every change to the row bumps the project's revision in the same transaction (see [Notifications](../concepts/notifications.md)). A project is a folder with a row: a folder without a row fails the project's read, and a row without a folder is not listed. An epic's state is a row in `board_epics` (see [Epic records](#epic-records)).

`EPIC.md` holds the epic's details in Markdown, frontmatter included. Its frontmatter may hold `waves`, the task order as a YAML list in which each item is one wave: a task ID (`566`) or task IDs joined by commas (`569,570,571`). The tasks of one wave can run in parallel, and a wave starts when every task of the earlier waves is Done. The API and `epic show --json` return the whole text as `document`, the text without frontmatter as `body`, and the parsed order as `waves` (a list of task ID lists).

```yaml
waves:
- 566
- 572
- 569,570,571
```


### Epic records {#epic-records}

An epic's state is one row of the `board_epics` table in `agboard.db`: `project_id`, `id` (the epic ID as text, such as `BUG`), and `doc`, the JSON document below, with the primary key (`project_id`, `id`) in a STRICT table. An epic exists only if it has a row; an `epics/<id>/` folder without one is not an epic. Every write of a row adds one to the project's counter in `board_revisions`, and a save that changes the epic's document writes the row and records a file write intent for `EPIC.md` in one transaction (see [Saving and recovery](../concepts/saving-and-recovery.md#file-intents)). The reader checks `doc` like a file: unknown fields, an unsupported `formatVersion`, and invalid values are `problems`. Those problems carry the label `projects/<project-id>/epics/<id>/epic.json` as `file`; the label names the record, and there is no file of that name. The folder `epics/<id>/` holds only `EPIC.md` and `assets/`. A backup of `shared/` alone therefore misses every epic's state; copy `agboard.db` with it after `agboard stop`.

An epic record holds `formatVersion`, `id`, `name`, `color`, `draft`, `attachments`, `createdAt`, and `updatedAt`, and may hold `planRequestId` (see [the creating request](#plan-request-id)).

```json
{
  "formatVersion": 1,
  "id": "BUG",
  "name": "Bug",
  "color": "#D9534F",
  "draft": null,
  "attachments": [],
  "createdAt": "2026-10-10T00:00:00Z",
  "updatedAt": "2026-10-10T00:00:00Z"
}
```

### Task records {#task-records}

A task's state is one row of the `board_tasks` table in `agboard.db`: `project_id`, `id`, and `doc`, the JSON document below, with the primary key (`project_id`, `id`) in a STRICT table. A task exists only if it has a row; a `tasks/<id>/` folder without one is not a task. Every write of a row adds one to the project's counter in `board_revisions`. The reader checks `doc` like a file: unknown fields, an unsupported `formatVersion`, and invalid values are `problems`. Those problems still carry the label `projects/<project-id>/tasks/<id>/task.json` as `file`; the label names the record, and there is no file of that name. The folder `tasks/<id>/` holds only `TASK.md` and `assets/`. A backup of `shared/` alone therefore misses every task's state; copy `agboard.db` with it after `agboard stop`.

A task record looks like this:

```json
{
  "formatVersion": 3,
  "id": 1,
  "title": "Implement the answer UI",
  "assignee": "ai",
  "epicId": null,
  "taskStatus": "todo",
  "agentStatus": "idle",
  "position": 1,
  "draft": null,
  "archivedAt": null,
  "requestAnswers": [],
  "createdAt": "2026-10-10T00:00:00Z",
  "updatedAt": "2026-10-10T00:00:00Z",
  "agentStatusChangedAt": "2026-10-10T00:00:00Z",
  "taskStatusChangedAt": "2026-10-10T00:00:00Z",
  "attachments": [],
  "agentId": null,
  "assignmentGeneration": 1,
  "runConnectionId": null
}
```

- `results` is written only when the task has at least one result, so a file from before results existed is unchanged and reads as `results: []`. The task format version is 3.
- `contentDigest` and `acceptanceDigest` identify the stored Markdown bytes and the last valid acceptance list. `externalEdit` indicates that a direct change to the list is awaiting review. See [Saving and recovery](../concepts/saving-and-recovery.md).
- Each `requestAnswers` item is `{requestId, actor, choiceId, choiceLabel, text, at}`. `choiceId` and `choiceLabel` are both `null` or both set; `text` is `null` or a valid answer; at least one of choice or text is present.
- Older short-request tasks may contain `simpleRequest` metadata. It remains readable for compatibility but new tasks do not write or use it to detect repeats.

In `TASK.md`, `history` is required (`history: []` is valid). New-task input may omit it or pass an empty list; non-empty history in creation input is rejected. Body and acceptance edits keep the latest history, and `edit --desc-file` never appends. `edit --desc-file` also keeps the stored `questions` refs and ignores `history` and `questions` in its input. A direct append may add only `at`/`reason` entries while keeping everything else; the CLI is preferred because it handles time and atomicity.

```yaml
---
acceptance: []
questions: [Q-12]
history:
  - at: "2026-10-15T01:30:00Z"
    reason: "Verified the setup guide links and recorded the result in the task body."
---
```

### Result plans {#result-plans}

A task can state at planning time what it will deliver and when. Each plan is an item of the top-level `resultPlans` list of `TASK.md`, kept apart from `acceptance`: a plan says what is delivered and under which condition it should be delivered, while an acceptance condition says what makes the task complete.

```yaml
---
acceptance:
  - id: AC-1
    text: The report covers every endpoint
    done: false
resultPlans:
  - id: RP-1
    content: A screenshot of the new layout
    condition: When the layout is fixed
    final: false
  - id: RP-2
    content: The working endpoint
    condition: When the endpoint answers its first request
    final: false
  - id: RP-3
    content: The finished report
    condition: When every acceptance condition is met
    final: true
history: []
---
```

| Field | Rule |
| --- | --- |
| `id` | `RP-<n>`: a positive number without a leading zero, unique in the task. Input may leave it out and the store assigns the next free number above every `RP-` number in the list; an ID that is written never changes, so a plan keeps its ID after the task starts and is read again. A stored file without an ID is a problem on that file. |
| `content` | What will be delivered. 1 to 2,000 characters after trimming; an empty text is an input error. |
| `condition` | When it should be delivered, in natural language. 1 to 2,000 characters after trimming; an empty text is an input error. |
| `final` | `true` for the final result, `false` or absent for an intermediate result. At most one plan is final. |

- Plans are optional. A task with no `resultPlans` key, `null`, or `[]` has none, and an existing task or result reads and writes as before. A task may have no intermediate plan, many, or only a final one. The list has at most 50 plans, and the list order is only the order they were written in: it is not a delivery order or a step order.
- Plans are written with the task: the file given to `add --desc-file` and to `edit --desc-file` may hold `resultPlans`, and the web API takes a `resultPlans` array on `POST …/tasks` and on the body-fields form of `PATCH …/tasks/{id}`. Plans without an ID get one in the same save. `edit --desc-file` replaces the whole list, like `acceptance`: keep the IDs of the plans that stay, and a plan left out is removed. The permissions of editing a task apply unchanged: a person's draft, a Done task, and an archived task refuse the same writes.
- Every other write (a move, a state change, a result, a history entry, a title edit) keeps `resultPlans` as it is, in its place in front of `history`. A task that is started keeps the same IDs, content, and conditions.
- A `resultPlans` that cannot be read (not a list, a plan that is not a mapping or has an unknown key, a missing or empty text, a bad or repeated ID, two final plans) is reported as a problem of the file, with the field `resultPlans[<index>].<key>`. The task then reads with `resultPlans: []` and `resultPlansError: true`, the same way an unreadable `acceptance` does, and the other fields are unaffected.

### Planned versions {#planned-versions}

The versions of a project are files, and the version of a task is a key of its `TASK.md`. Both the board and the CLI (`version`, `edit --planned-version`, `epic plan`) write them through the file store, and a person can write them by hand.

- **The list.** A project's versions are the file stems of the `*.md` files directly inside `docs/release/` of its Docs folder: `docs/release/v1.8.0.md` lists `v1.8.0`. Subfolders, files with another extension, hidden files, and files whose stem is not a valid version name are ignored (`TEMPLATE.md`, the release template, never lists a version, and `TEMPLATE` cannot be used as a version name), and so are `*.md` files elsewhere in the Docs. The list is sorted naturally, newest first: digit runs compare as numbers, so `v1.10.0` comes before `v1.9.0`, and the CLI, the web API, and the Summary all return that order. Each project's list is its own, and a project lists at most 200 versions.
- **The template.** `docs/release/TEMPLATE.md` is the release-note template. When it is missing, adding a version first writes a standard one: an opening sentence to replace, then `## Changes`, `## Fixes`, `## Breaking changes`, and `## Required update steps`, each holding `None.`. An existing template is read as it is and never rewritten, so a project can edit it.
- **The generated document.** `release doc` and `POST …/release-doc` write the generated block of a version into `docs/release/<version>.md`, between the lines `<!-- agboard:generated:start -->` and `<!-- agboard:generated:end -->`, and keep every other byte of the file. A file without markers gets the block appended; a file with damaged markers is refused (`release_doc_refused`). A new project has an empty `docs/release/` folder, and an existing project gets it when a version is first added or generated. See [Generate a release document](../../guide/reference/cli.md#generate-a-release-document).
- **Adding.** `version add`, `POST …/versions`, and setting a release version that is not listed yet create `docs/release/<version>.md` as a copy of the template, and `docs/release/` when it is missing. Each file is written whole to a hidden temporary file and linked into place, so it appears complete or not at all and never overwrites an existing one: a version that already has its file is already listed and the call answers `changed: false`. The file's content is not board data, so the same file holds the release document. Adding a version does not change the release version.
- **The release-work card.** The same operation issues one Backlog card, assigned to the AI, titled `Release <version>` (`<version> をリリースする` when the board language is Japanese). Its `plannedVersion` is that same version, so the card is planned for the release it documents (the creation history entry records the card as created; no separate planned-version entry is added). Its `TASK.md` frontmatter holds two acceptance conditions, `AC-1` (the release notes in `docs/release/<version>.md` are written from the template) and `AC-2` (the release is published and confirmed to have reached users), and one final result plan, `RP-1` (a report of the published release with a link to it), written in the board language. The body repeats no checklist; it says that the work starts only after a person sends the card to Todo, and that Done moves the release version. The card carries `releaseNotesVersion: "<version>"` in the task record. Before it creates a card, the operation looks for any card, archived ones included, with that key, so adding the same version again, or retrying after a failure, issues no second card. The file is created first and the card second, both under the project's write lock: if the card cannot be created, the version stays listed and adding it again issues the card. Setting a release version issues the card only when it also creates the file. A card whose record cannot be read is skipped, so it never blocks adding a version.
- **The release version advances when the card is Done.** When a card carrying `releaseNotesVersion` reaches Done, by any path (the CLI, the web API, or the automatic Done of met acceptance conditions), and that version is the project's release version, the release version moves to the nearest newer listed version, in the order of the version list. The advance runs in the same write lock as the move and saves the project's row before the card, and the card's history records `Release version moved from <old> to <new>.` (`リリース版を <old> から <new> に進めました。` in Japanese). When no newer version is listed, the release version stays and the history records `Release version stays at <version>: no newer version is listed.` Nothing happens, and nothing is recorded, when the release version is another version, when the card moves to a lane other than Done, or when the card is already Done. Only the card's first completion can move the release version: that completion writes `releaseCompletedAt` in the task record (even when nothing advances), and a card that is reopened and finished again changes nothing, whatever versions are listed by then.
- **The release version.** The project's row may hold `release_version`, a version name, or `NULL`. There is no list of versions in the database. A release version must name a listed version when it is set through the CLI or the API. If its file is removed later, the project keeps the stored name but reads as having no release version: `version ls`, the web API, and the Summary report `releaseVersion: null`, `--release-version` fails with `no_release_version`, and the `current` choice is refused. Nothing is cleared, so adding the file again brings the release version back.
- **A version name** is 1 to 64 characters with no whitespace or control characters, no file-name characters (`/ \ : * ? " < > |`), and no leading dot, because it is also a file name. It is kept and compared exactly, so `v1.8.0` and `1.8.0` are two versions. No format such as semver is required.
- **A task's plan.** `TASK.md` frontmatter may hold a top-level `plannedVersion: v1.8.0`. An absent key, `null`, and a blank value mean unplanned. The task record holds no plan. A person can add, change, or remove the key by hand, and the board and the CLI show the edit like any other `TASK.md` change. A hand-written name that is not listed still loads and is shown as written; only the CLI and API writes check the name against the list. A value that is not a string, such as a number or a list, is a problem on that file (field `plannedVersion`), the same way an unreadable `acceptance` is, and the task reads as unplanned. Quote a name that looks like a number (`"1.8"`).
- **Nothing assigns a version automatically**, and the release version never reaches a task by itself. Assigning the project's release version stores that version's name at the moment of saving. Changing the release version later moves no task.
- **History.** Each real change appends one ordinary entry to the `TASK.md` history in the same save as the key, such as `Changed planned version from v1.8.0 to v1.9.0.` The reason is English or Japanese by the same rule as other automatic entries (`リリース予定のバージョンをv1.8.0からv1.9.0に変更しました。`; no plan reads `none` or `なし`). That entry is the record of the version before, the version after, and the time. Setting the version a task already has is a no-op: nothing is saved, no history is added, and `updatedAt` does not move. A write replaces a `plannedVersion` that cannot be read.
- **Writing.** Every write runs under the project's write lock and saves with the atomic task save, after reading the latest files, and it keeps every other frontmatter key, the key order, and the body. A new key is written in front of `history`. A retry or a concurrent set of the same version therefore records one change. Setting every task of an epic saves each task on its own: it skips archived tasks (and, for an AI, drafts and Done tasks), leaves tasks that already have the version untouched, and reports which tasks changed, stayed, or were skipped. A failure part way leaves earlier tasks changed, and a retry finishes the rest.
- **Live updates.** The watcher treats a path directly under `docs/release/` as a Docs change and as a project change: it sends a `docs` event, reloads the project, and sends `changed` for the project when the list or the release version differs. The project version covers the names of the version files, not their contents, so editing a release document does not move the board.

Moving a task from `v1.8.0` to `v1.9.0` changes only these parts of `TASK.md`:

```yaml
plannedVersion: v1.9.0   # was v1.8.0
history:
  - at: "2026-10-05T03:00:00Z"
    reason: "Changed planned version from none to v1.8.0."
  - at: "2026-10-06T03:00:00Z"   # added
    reason: "Changed planned version from v1.8.0 to v1.9.0."   # added
```

### Results {#results}

A result is something the requester can look at, delivered by an agent with `agboard result add` (see [Deliver a result](../../guide/reference/cli.md#deliver-a-result)). Results are stored in the task's record rather than in `TASK.md`, because they are structured data a client reads by version; history stays the only time-ordered text in `TASK.md`. Each entry of `results` has:

| Field | Meaning |
| --- | --- |
| `version` | A positive integer that starts at 1 for each task and grows by one. It never changes or repeats, so a task, a result, and its version name one delivery. |
| `key` | Identifies the delivery for retries: the `--key` the agent gave (1 to 64 characters of letters, digits, `.`, `_`, `:`, `-`), or by default 32 hex digits derived from the kind, summary, link, and the image bytes in order. A key is unique within the task. |
| `kind` | `progress` for an intermediate result, or `final`. |
| `title` | The heading of the result, 1 to 80 characters on one line: the `--title` the agent gave, or for a result recorded without one, the first sentence of `summary` with its Markdown marks removed (up to the first line break, `。`, `！`, `？`, or `.`, `!`, `?` followed by white space or the end), cut to 80 characters with a final `…` when it was cut. It is always written for new results. A result stored before titles existed has no `title`; readers derive it from `summary` the same way, so the field is always present in the JSON the CLI, the web API, and the hook return. |
| `summary` | 1 to 2,000 characters of text. A publication record (`result add --published V`) has no field of its own: its first line is `Published: V` and its `link` is required, which is what `release doc` reads. |
| `attachmentId` | Optional. The ID of the image of a result that has exactly one image, in the task's `attachments`; the file is read from the attachment route. A result with one image is written with this field so that older versions still read the file. |
| `attachmentIds` | Optional. The IDs of the images of a result that has two or more, in the order the agent gave them, up to 20. Readers take the images from `attachmentIds` when it is present and otherwise from `attachmentId`, so data written with one image keeps working. An image a result uses by either field cannot be deleted. |
| `link` | Optional. A URL or a storage location of the main artifact, 1 to 2,000 characters on one line. It is stored as given; Agent Board never opens it. |
| `planId` | Optional. The ID (`RP-<n>`) of the [result plan](#result-plans) this result delivers (`result add --plan`); absent for a result recorded without a plan. It is the only place the link is stored. |
| `at` | UTC time the result was recorded. Together with `title` it lets the server list the results recorded in a period without reading `summary`. |

A plan counts as delivered while a saved result carries its `planId`; nothing is stored in the plan itself, and `show --json` and the API return it as `deliveredResultVersion` on each plan: the `version` of the result that delivers it, or `null` while it is undelivered. A plan is delivered by at most one result: a second, different result against it is refused with `result_plan_delivered`, and repeating the same delivery finds the first one. Editing the plans afterwards does not change a stored `planId`.

Recording a result changes neither `taskStatus` nor `agentStatus`. Under one project lock it writes the images (if any, in order), then saves the task's record and `TASK.md` together with one history entry. If an image is refused or the save fails, the image files written so far are removed and no entry exists, so a failed save is never something to deliver. If the key already exists with the same content, nothing is written and the existing entry is returned. A task holds at most 100 results.


### Project documents {#project-documents}

A project's agent registry, its connections, and the IDs of its messages set aside are three documents of the project, each one row of the `board_project_docs` table in `agboard.db`: `project_id`, `id` (`agents`, `connections`, or `set_aside`), and `doc`, the JSON document described in [Agents and connections](#agents-and-connections) (for `set_aside`, in [Messages set aside](#messages-set-aside)), with the primary key (`project_id`, `id`) in a STRICT table. A project has a document only if it has a row; a missing `agents` row is an empty registry, and a missing `connections` row means no connections. Saving `agents` or `connections` writes its row and adds one to the project's counter in `board_revisions` in one transaction; saving `set_aside` adds one to the separate counter `<project-id>/notify` instead. Approving an orchestrator commits the answer to the approval request, the new connection, and the task records the answer touches in one database transaction (see [Saving and recovery](../concepts/saving-and-recovery.md#saving-messages)). The reader checks `doc` like a file: unknown fields, an unsupported `formatVersion`, and invalid values are `problems`. They carry the labels `projects/<project-id>/agents.json` and `projects/<project-id>/.internal/connections.json` as `file`; each label names the record, and there is no file of that name. Emptying a project (`init`) deletes only its task, epic, and message records, so the documents are kept, with the agents and the connections. Deleting a project (`project rm`) deletes all of its records, the documents included.

### Agents and connections {#agents-and-connections}

A task record has `formatVersion: 3`. Besides the fields above it holds `agentId` (`null`, or the `A-<n>` of the agent that owns the card; always `null` on a person's card), `assignmentGeneration` (an integer from 1 that goes up at every claim and assignment), and `runConnectionId` (the connection that set the task running, `null` otherwise). Any other version is `format_unsupported`; nothing is converted.

The `agents` document of a project is `{formatVersion: 1, nextAgentId, agents: [{id, name, roles: {planning, execution}, maxSessions, tool?, createdAt, archivedAt}]}`. `tool` names the AI tool that runs the agent's tasks: `codex`, `claude-code`, or `external:<id>` of a provider in the `providers` row; it is written only when it is set, and a document without it loads as "no tool" at the same `formatVersion`. `roles.planning` and `roles.execution` are booleans; an agent with both false has no role. The agent for a role is the first live agent, by ID number, that has the role (see [Choosing an agent and the write guard](../concepts/agents.md#write-guard)). A document with a field this version does not know, such as an earlier `role` or `isDefault`, is rejected as invalid (`file_invalid`) with the reason. The ID (`A-1`, `A-2`, ...) never changes and is never reused, so a rename or a role edit keeps every card's `agentId`. A live name is unique, at most 50 characters. Deleting an agent sets `archivedAt`.

`maxSessions` is a positive integer and defaults to 3 when absent.

A card's agent is kept in one place, the card's `agentId`; `agboard.db` does not keep it. An AI card whose `agentId` is `null` runs as the first live agent with the execution role, and every view and check of the card fills it in by that one rule (`AgentsFile::agent_of_card`). A card's run that waits to start reads the card's agent when it starts, so a change of the agent while it waits reaches the run. The attempt then records the agent it runs as in `scheduler_dispatches.agent_id`.

The `connections` document of a project is `{formatVersion: 1, connections}`. A connection holds `id` (`C-<hex>`), `role`, `agentId`, `secretDigest`, `tool`, `sessionLabel`, `sessionKey`, `workingFolder`, `processPid`, `processFingerprint`, `approvedAt`, `approvedVia`, `issuedAt`, `lastActivityAt`, `revokedAt`, `replacedBy`, and, on an agent connection the board opened for one of its runs, `run` and `attemptId` (the attempt in `agboard.db` it was opened for, by which the board releases it when that attempt ends, also after a restart). The document keeps only the active connections: a revoked record authorizes nothing, so it is dropped the next time the document is saved. Only the digest of the secret is stored, in `agboard.db`, which is machine-local; the secret itself is never written to a shared file or to the database. The board gives it to the session it starts in `AGBOARD_CONNECTION_SECRET`.

`role` is `agent` or `orchestrator`. An `agent` connection is the one the board opens for a session it starts: `agentId` is the agent it works as, and the orchestrator-only fields (`sessionKey`, `workingFolder`, `processPid`, `processFingerprint`, `approvedAt`) are `null`. An `orchestrator` connection is one the user approved for their own chat: `agentId` is `null`, `sessionKey` identifies the chat session, `workingFolder` is the folder it works in, `processPid` and `processFingerprint` (process id plus start time) identify its process, `approvedAt` is when the user approved it, and `approvedVia` (`phone` or `local`, left out when not recorded) is where. Opening an orchestrator connection revokes only the earlier active one of the same `sessionKey`; agent connections are never replaced by it, and an orchestrator is never counted as an agent's active connection.

`run` names the board run an agent connection belongs to: `{"kind": "card", "taskId": <n>}` for the run of a card, `{"kind": "epic", "epicId": "<ID>"}` for the run of an epic, or `{"kind": "request", "requestId": "Q-<n>"}` for the planning run of that request. The questions a session asks on a planning run's connection are recorded on its request (see `request` below). A connection without `run` is the agent's session connection. An agent can hold one active connection per run, so its cards run side by side: a new run of a card (or of an epic) replaces only the earlier connection of the same card (or epic), a planning run replaces nothing, and a new session connection replaces only the agent's earlier session connection. The `connections` document keeps `formatVersion: 1`, and a record without `role` is rejected as invalid.

## Message records {#message-records}

A question from an agent to a person and a request from a person to an agent are both stored as one message record: one row of the `board_messages` table in `agboard.db`, with `project_id`, `id` (`Q-<n>`), and `doc`, the message text (YAML frontmatter, then the Markdown text as the body), and the primary key (`project_id`, `id`) in a STRICT table. This text is what `QA.md` was, and its format is described below. A message exists only if it has a row. Every write of a row adds one to the project's counter in `board_revisions`, and a message change commits with the task records it touches in one transaction (see [Saving and recovery](../concepts/saving-and-recovery.md#saving-messages)). Only the images are files: images sent with a request, or attached to a question with `message ask`, are kept in `qa/Q-<n>/attachments/`, and a message without images has no `qa/Q-<n>/` folder at all; the body refers to one as `![](attachments/<name>)`. In a task's history entry, which copies the question body, the reference is written `![](attachments/Q-<n>/<name>)` so it names the question. Questions and requests share one number sequence, taken from `next_question_id` in the project's row, so `Q-<n>` is unique in the project whichever kind it is. The IDs of a project's messages are read from the database, not from folders.

A question:

```markdown
---
from: ai
to: human
tasks: [12]
choices:
  - { id: delete, label: Delete them }
  - { id: keep, label: Keep them }
recommended: keep
reply:
  choice: keep
  images:
    - screen.png
  via: ui
  at: 2026-11-14T02:41:10Z
  acceptedAt: 2026-11-14T02:50:00Z
createdAt: 2026-11-14T02:30:00Z
---
Should existing records be deleted or kept?
```

A request:

```markdown
---
from: human
to: ai
acceptedAt: 2026-11-14T03:10:00Z
createdAt: 2026-11-14T03:00:00Z
---
Add a dark theme to the settings screen.
```

`from` decides the kind: `ai` is a question (`to: human`), `human` is a request (`to: ai`). Unknown frontmatter keys are refused.

| Field | Rule |
| --- | --- |
| `from`, `to` | `ai` and `human` for a question; `human` and `ai` for a request. |
| body | The text. A question is 1 to 5,000 characters; a request is 1 to 20,000 characters. |
| `createdAt` | When the message was created. |
| `withdrawnAt` | `null` or when it was withdrawn. A message with a reply or an acceptance is not withdrawn. |
| `heldAt` | Questions only; left out unless set. When the question was asked during sleep mode and held back. It is removed when sleep ends and the question is released. |
| `kind` | Questions only; left out for a decision. `notice` marks a question that needs no answer: the agent decided and went on. No task waits on a notice; its `choices` are `ok` first, then optionally `redo` and `stop`, and `recommended` is `ok`. A notice nobody answers is withdrawn after 7 days. See [Notices](../concepts/history-and-decisions.md#notices). |
| `urgent` | Questions only; left out unless set. The reason given with `message ask --urgent --reason`, as one line of 1 to 500 characters. An urgent question asked in sleep mode has no `heldAt`: it is open at once. |

Fields of a question:

| Field | Rule |
| --- | --- |
| `tasks` | Optional. The task numbers the question was asked for. It is kept in step with those tasks' `questions` by `message link` and `message unlink`. |
| `choices` | Optional. 2 to 10 items with an ID unique in the question (1 to 64 characters of `[A-Za-z0-9_-]`) and a label of 1 to 200 characters. Without choices, the question is answered with text. |
| `recommended` | Optional. One choice ID. |
| `request` | Optional; left out unless set. The request (`Q-<n>`) whose planning session asked the question. `message ask` writes it from the connection of the session, which the board opened for that request's planning run; it is never taken from the command's arguments. |
| `reply` | `null` until answered. `choice` is never set when the question has no choices, and with choices at least one of `choice` and `text` is set; `text` is 1 to 2,000 characters and required when there are no choices; `images` is optional (omitted when empty): up to 20 plain file names of the pictures the person attached, stored in the question's `attachments/` next to the pictures of the question itself; `via` is `ui`, `chat`, or `cli`; `at` is when it was recorded. `acceptedAt` is optional: absent or `null` until an agent takes the answer in, then when it did. |

Fields of a request:

| Field | Rule |
| --- | --- |
| `acceptedAt` | `null` until an agent accepts it, then when it was accepted. |
| `target` | Optional; left out unless set. The number of the card the request is a note for. A request with a target is a note in that card's inbox. It is not a task link: `tasks` of the common message shape stays empty for a request, so no band or notification treats the card as waiting. A card that is Done or archived cannot be a target when the request is sent. |
| `agentId` | Optional; left out unless set, and never with `target`. The agent (`A-<n>`) the person chose to plan a request with no card. The plan runs with it, and the cards the plan makes are given to it when the plan ends. Without it the request is planned by the first agent with the planning role. |
| `plan` | Optional; only on an accepted request without `target`, written by the board when it starts the planning session and when the session ends. `state` is `planning` while the session is queued or runs, `awaiting` when the session ended without making a card and left a decision it asked for the request unanswered, `done` when the plan made a card or an epic, and `failed` otherwise. `endedAt` is set once the session ended; `cards` and `epic` are what the plan made; `failure` (`error`, `stopped`, or `empty`) says why a failed plan made nothing, and is never set on a plan that is awaiting. |
| `deliveryWay` | Optional; only with `target` and `deliveredAt`. How the note reached the agent: `live` (typed into the running session), `resume` (handed over when a stopped session was resumed), `hook` (handed over by the agent's hook), or `brief` (added to the first instruction when the card started). Left out when the way was not recorded. |
| `deliveredAt` | Optional; only with `target`. When the note was delivered. Written once; a later delivery changes nothing. |
| `acknowledgedAt` | Optional; only with `deliveredAt`, and not before it. When the agent acknowledged the note with `message ack`. The same write sets `acceptedAt` (so the request leaves the open list), sets `deliveredAt` when it was empty, and adds one history line to the card. |

A note has a delivery state, derived and never stored: `pending` without `deliveredAt`, `delivered` with it, and `acknowledged` with `acknowledgedAt`. A request without a target has no delivery state (`delivery` is `null` in the API). Every note sent to a card is kept; withdrawing one leaves it out of the card's inbox.

The state is not stored. A message is withdrawn when `withdrawnAt` is set, closed when its question has a `reply` or its request is accepted, held when a question has `heldAt` (and no reply), and open otherwise. The CLI and API report a question's status as `held`, `open`, `answered`, or `withdrawn`, and a request's as `open`, `accepted`, or `withdrawn`; the filter words shared by both are `open`, `closed`, and `withdrawn`.

A reply is written once, by a person, and an acceptance once, by an agent. That holds for a request's `acceptedAt` and for a reply's `acceptedAt` alike. An answer a person gave in the chat and an agent recorded for them (`via: chat`) is written already accepted. Nothing is written after a withdrawal. The tasks that refer to a question (`referencedBy`) are found from the tasks' `questions`, not from this file.

A message record that cannot be read or breaks a rule above is left out of every list and reported in `problems` as `projects/<id>/qa/Q-<n>/QA.md`; the label names the record, and there is no file of that name. Writes to it fail with `file_invalid`. A task that refers to a question whose record cannot be read is Awaiting answer. A backup of `shared/` alone misses every message; copy `agboard.db` with it after `agboard stop`.

Back up by stopping the server with `agboard stop` and copying `agboard.db` together with `shared/`; a project folder alone misses the project's row and every task's state. Restore by putting them back together. There are no export or import commands. See the [data guide](../../guide/operations/data.md).

## The runtime database {#runtime-database}

`<data-root>/agboard.db` is the SQLite database of the engine that runs work (`src/system/`). It holds what is about the runs, each project's row, and the state of every task (`board_tasks`) epic (`board_epics`), message (`board_messages`), each project's agents, connections, and IDs set aside (`board_project_docs`), and its periodic summaries (`board_summaries`), and the app-level settings (`app_documents`); the bodies, epic documents, and history stay in the files above, and so do the images of messages. The database is machine-local and is not part of the shared area, so a backup of `shared/` alone does not include it: copy `agboard.db` together with `shared/` after `agboard stop`. Documents it refers to by hash are in `agboard.db.objects/` beside it.

The schema has one definition, `src/foundation/database/schema.sql`, and the file carries an application id and a `user_version` (`SCHEMA_VERSION` in `src/foundation/database/mod.rs`). The foundation opens the file for every layer (`RuntimeStore` in `src/system/store/` delegates to it): opening a new or empty file creates the whole schema in one transaction and stamps both, then switches the file to `journal_mode=WAL`, which persists in the file. Every connection uses `synchronous=FULL`, `foreign_keys=ON`, and a 5 second busy timeout. On unix the file is created owner-only, and SQLite gives its `-wal` and `-shm` files the same permissions. A process that opens the database keeps one idle connection to it until it exits, so the last connection never closes while the process runs: in WAL mode that close checkpoints the log and tears down the shared memory under a process-wide SQLite lock, which made every other open in a busy server wait. The run-state reader opens the file read-write with `query_only` set, because a read-only connection cannot create the `-shm` file. There are no migrations:

- A file that belongs to another application is refused as foreign.
- A file at any other version is refused with an error that names both versions, and is left unchanged. Move it aside, and the next start creates a new one.

A change to the schema edits `schema.sql` and raises `SCHEMA_VERSION`.

| Table | Holds |
| --- | --- |
| `board_tasks` | One row per task: `project_id`, `id`, and `doc`, the task's state as one JSON document (see [Task records](#task-records)). Primary key (`project_id`, `id`); a STRICT table. |
| `board_epics` | One row per epic: `project_id`, `id` (the epic ID as text), and `doc`, the epic's state as one JSON document (see [Epic records](#epic-records)). Primary key (`project_id`, `id`); a STRICT table. |
| `board_messages` | One row per message: `project_id`, `id` (`Q-<n>`), and `doc`, the message text with its YAML frontmatter (see [Message records](#message-records)). Primary key (`project_id`, `id`); a STRICT table. |
| `board_project_docs` | One row per project document: `project_id`, `id` (`agents`, `connections`, or `set_aside`), and `doc`, the JSON document of the agent registry, the connections, or the IDs set aside (see [Project documents](#project-documents)). Primary key (`project_id`, `id`); a STRICT table. |
| `board_summaries` | One row per periodic summary: `project_id`, `id` (`s-<window end>`), and `doc`, the summary as one JSON object (see [Periodic summaries](#periodic-summaries)). Primary key (`project_id`, `id`); a STRICT table. |
| `app_documents` | One row per app-level setting: `id` (`preferences`, `notification_settings`, `monitor_connection`, `modes`, `onboarding`, `remote_devices`, `push_subscriptions`, `push_ledger`, `vapid_key`, `bindings`, or `providers`) and `doc`, the JSON document of that setting (see [Display preferences](#display-preferences), [Phone notification settings](#phone-notification-settings), [Monitor connection settings](#monitor-connection-settings), the `modes` and `providers` bullets of the data-area list, [First-run guide](#first-run-guide), and [Folder bindings](#folder-bindings)). Primary key `id`; a STRICT table. A change reads and replaces the row in one transaction. |
| `app_hook_sessions` | One row per agent session the hook has served: `key` (the session key), `doc` (`{version, reminders, nextTaskSent}`, the last board `version`, the reminder keys shown, and the tasks the Stop hook asked to start), and `seen_at` (Unix seconds of the last write). Primary key `key`; a STRICT table. A session start prunes the rows not written for seven days. |
| `app_write_leases` | One row per write lease that is held: `key` (`project/<id>` or `bindings`), `owner` (a token of the holding operation), `pid` and `fingerprint` (the holding process, to tell whether it is gone), and `acquired_at` (Unix seconds). Primary key `key`; a STRICT table. A row lives only while an operation runs (see [Locks](../concepts/saving-and-recovery.md#locks)). |
| `board_revisions` | One row per project: `project_id` and `revision`, a counter every board write transaction adds one to. A project's summaries and set-aside IDs have a row of their own, with the key `<project id>/notify` in `project_id`; the follower reads it as a change of the summaries. |
| `board_file_writes` | The file write intents of [saving and recovery](../concepts/saving-and-recovery.md#file-intents), one row per document a transaction is about to replace or delete: `project_id`, `path` (relative to `shared/`, with `/` separators, unique), `old_digest` (hex SHA-256 expected on disk first; `NULL` when the file must not exist), `new_digest` and `new_bytes` (both `NULL` for a delete), and `created_at`. The row lives from the commit until the file is replaced. |
| `work_items`, `sessions`, `attempts` | One row per card or epic the engine knows (`lane`, `phase`), the provider sessions of a work item (`native_id` is the provider's own session id), and the attempts to run a session. |
| `attempt_usage` | The usage of an attempt as the provider reported it over ACP: `input_tokens` (without the cache reads and writes), `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `thought_tokens` (the thinking part of the output), `cost_amount` and `cost_currency` (only when the provider gave a cost, never estimated), and `updated_at`. The runs of a card, a resume and a recovery each start an attempt, and so does the run of an epic, so their usage stays apart and adds up by owner (`owner_usage` and `epic_run_usage` in `src/system/runs/usage/store.rs`). An attempt that reported nothing has no row. The row goes with its attempt. |
| `scheduler_work` | What waits to run: `work_id`, `provider` (`codex`, `claude_code`, or `external:<id>`), `agent_id` (the agent of a run that has no card, an epic's run or a request's planning run, and of a card's run that runs as another agent than the card's, such as a hand-over to recover it; `NULL` for a card's run of the card's own agent, which reads it from the card when it starts), `planning_authorized`, `waiting_reason`, `retry_at`, and `retry_count`. |
| `scheduler_dispatches`, `scheduler_workspaces`, `scheduler_waiting`, `scheduler_provider_wait` | The reservation of a session slot and a workspace before a child process starts, with the agent the attempt runs as (`scheduler_dispatches.agent_id`, fixed at the reservation; the per-agent session limit counts it, and it says which agent a saved session belongs to), the process id and fingerprint, the sessions that wait for an answer, and when a provider may be tried again after a rate limit. There is no global limit of sessions: the limit is each agent's `maxSessions`. |
| `board_runs` | The link from a work item to what the board started it for, and how it ended. A row names a card (`task_id`) or, for a planning run, a request (`request_id`): exactly one. `task_id` is negative for the run of an epic (the key in `epic_runs`). It also holds `brief` (a planning run's first instruction), `baseline` (no longer written or read; the items a plan made carry their request in their own records, see [`planRequestId`](#plan-request-id)), `linked_at`, `started_at`, `state_changed_at`, `ended_at`, `exit_code`, `denied_tools`, `stopped_at`, `resume_failed_at`, `resume_fallback`, `forced` (1 for a card's run that a person explicitly had started alone outside its planned epic's run, and for the runs that continue it), and for a request that carries on to implementation `implement`, `follow_up_at`, `follow_up`, and `follow_up_task`. A request can own several runs one after another. |
| `epic_runs` | The run of an epic: `project_id`, `epic_id`, `run_key` (a negative number allocated once and never reused), and `updated_at`. It has no agent column: the agent is a field of each card. The row goes, with the epic's rows in `board_recovery`, when the epic is deleted (from the screen or the command line, and else at the next run-state sweep), and when the epic is done or has no card of the run left and nothing goes by the key any more: no open work item and no worktree. A later run of the epic then gets a new key. |
| `board_recovery` | The ledger of automatic recovery: per owner (`card:<id>` or `request:<id>`) and kind of stop, `attempts`, `first_at`, `last_at`, `progress`, `left_agents`, and the `question_id` of the question raised when recovery gave up. |
| `board_worktrees`, `board_worktree_settings`, `board_worktree_projects` | The git worktree of each card or epic run (`mode`, `state`, `branch`, `base_sha`, the setup command's exit and log), the worktree limit (`max_worktrees`, `NULL` for no limit), and each project's setup command, timeout, and seed paths. |
| `work_documents`, `plan_revisions`, `execution_contracts` | The documents, plan revisions, and execution contracts of a work item. A plan revision or contract cannot be updated or deleted once stored. |

The rows of a run that has ended stay as its history while its card is there, done or archived included: `work_items`, `sessions`, `attempts`, `attempt_usage`, `scheduler_dispatches` (`released`), `board_runs`, and the `removed` rows of `board_worktrees`. The run log, the run state, and the run summary are read from them. When it ends, a run gives back only the rows a waiting or held run needs: its workspace reservation, its place in `scheduler_waiting`, and a deleted owner's `board_recovery` rows.

The rows of a deleted owner go once nothing goes by its number any more (no open work item and no worktree): the run-state sweep deletes its `board_runs`, `sessions`, `attempts` (with their `attempt_usage`), `scheduler_dispatches`, `scheduler_work`, `scheduler_workspaces`, `scheduler_waiting`, `board_worktrees`, and `board_recovery` rows (`purge_owner_rows` in `src/system/cleanup/purge.rs`). A deleted owner is a card whose folder is gone from a project folder that is there, and the run of an epic whose record (`epic_runs`) was let go of, which nothing can read any more. Three things stay. The closed work item stays with its documents, plan revisions, and execution contracts, because a stored contract can never be deleted. The git worktree row of an epic's run stays when it was removed or never made, so its key, and the branch named after it, is never given to another epic. And a project whose whole folder is gone keeps its rows, so a shared area that cannot be read for a moment never looks like every card deleted.

The run state of a card is not a column: it is derived from these rows, and `agentStatus` in the task record is not read for a card the board runs (see [Derived run state](../concepts/tasks-and-states.md#derived-run-state)). Triggers keep `board_runs.started_at` and `state_changed_at` current from the scheduler's own writes.

## Monitor connection settings

The ngrok remote connection keeps its non-secret settings in the row `monitor_connection` of `app_documents` in `agboard.db`. The row belongs to the application: it is written by the PC settings screen, by `serve`, and by [`agboard setup remote`](../../guide/reference/cli.md#save-the-remote-access-settings), not by hand, and it is not part of the shared area, so it is not backed up with a project. A save replaces the row in one transaction. A command or the server that reads the settings in order to change them also holds the lock file `<data-root>/.internal/monitor-connection.lock` from the read to the save, together with the keychain access in between.

```json
{
  "formatVersion": 1,
  "revision": 3,
  "enabled": true,
  "provider": "ngrok",
  "domain": "example.ngrok-free.dev"
}
```

| Field | Rule |
| --- | --- |
| `formatVersion` | Always `1`. Any other value, an unknown field, or a malformed document makes the settings unreadable (`config_unreadable`); the PC entrance keeps working and saving new settings replaces the row. |
| `revision` | Increases with each save, including a save from the command line that only changes the token. The settings API uses it to detect a change made on another screen, and a running server uses it to notice a change made by the command line. |
| `enabled` | Whether the connection starts again with the next `serve`. A stop saves `false`. |
| `provider` | Optional. `ngrok` (the default when left out) or `tailscale`: how the phone reaches the board. Any other value makes the settings unreadable. |
| `domain` | Optional. The ngrok domain the endpoint is requested on, a bare lower-case host name, so the public address is the same at every start. Left out when none is saved. A saved value that is not a bare host name is ignored when read. `AGBOARD_NGROK_DOMAIN`, when set, is used instead of it and is never written to the row. |

The row never holds the ngrok token, the phone passcode, a session, or a CSRF token. A token the user chooses to save lives in the PC's secure storage (the OS credential store) instead (service `agent-board`, account `ngrok-authtoken`). 


## Registered devices

The phones and browsers that entered the passcode keep their registration in the `remote_devices` row of `app_documents` in `agboard.db`. Like the settings it belongs to the application: it is written only by the entrance and the PC dialog, replaced in one transaction, and not part of the shared area. It stays across a pause, a restart, and an update.

```json
{
  "formatVersion": 1,
  "devices": [
    {
      "id": "dev_0123456789abcdef",
      "tokenHash": "<SHA-256 of the device token, hex>",
      "label": "iPhone / Safari",
      "origin": "https://example.ngrok-free.dev",
      "createdAt": "2026-11-19T09:00:00Z",
      "lastSeenAt": "2026-11-20T08:30:00Z"
    }
  ]
}
```

- `tokenHash` is the only trace of the device token; the token itself is in the phone's cookie and nowhere else. `origin` is the public address the device was registered for; a cookie presented at another address does not match.
- `label` is a short name from the browser's `User-Agent`, only to tell devices apart. `lastSeenAt` is updated when the device comes back without a session.
- A row that cannot be read, or has another `formatVersion`, is treated as an empty list: no device is accepted until it is registered again, and the next change writes a new row. At most 32 devices are kept.

## Web Push subscriptions

The Web Push subscription of each registered device is kept in the `push_subscriptions` row of `app_documents` in `agboard.db`, and the VAPID key pair that identifies this board to push services in the `vapid_key` row. Both belong to the application: written only by the entrance and the PC's device removal, each replaced in one transaction, and not part of the shared area. They stay across a pause, a restart, and an update.

```json
{
  "formatVersion": 1,
  "subscriptions": [
    {
      "deviceId": "dev_0123456789abcdef",
      "endpoint": "https://web.push.apple.com/...",
      "p256dh": "<unpadded base64url, 65 bytes>",
      "auth": "<unpadded base64url, 16 bytes>",
      "createdAt": "2026-11-19T01:00:00Z"
    }
  ]
}
```

The `vapid_key` row is `{"formatVersion": 1, "pkcs8": "<base64url PKCS#8 private key>"}`; the private key is never sent anywhere except as a signature. There is one subscription per device id. An unreadable subscription row is treated as empty, and a lost key row is replaced by a new key pair, which drops the subscriptions made for the old one.

## Push delivery ledger

What was sent to which device is kept in the `push_ledger` row of `app_documents` in `agboard.db`, so a restart, or a second read of the same board data, never sends the same notification twice. Like the other app rows it is written only by the server, replaced in one transaction, and not part of the shared area.

```json
{
  "formatVersion": 1,
  "entries": [
    {
      "deviceId": "dev_0123456789abcdef",
      "key": "result:2:0123456789abcdef0123456789abcdef:12",
      "state": "sent",
      "attempts": 1,
      "at": "2026-11-20T08:30:00Z",
      "retryAt": null
    }
  ]
}
```

- `key` names one occurrence on the board: `result:<version>:<project>:<task>`, `question:<id>:…`, or `history:<n>:…`. It is also the notification's `tag`.
- `state` is `sent`, `pending` (the push service did not take it; `retryAt` says when to try again, and `payload` holds the title, body, link path and tag to send again), `skipped` (the remote connection was down), or `dropped` (refused, or given up after five tries).
- Finished entries are kept for 14 days and at most 2000. A file that cannot be read is an empty ledger, and a save that fails is ignored; the board never waits for it. Removing a device removes its entries.

## Periodic summaries

Every project keeps its periodic summaries in `agboard.db`, one row of the `board_summaries` table for each: `project_id`, `id`, and `doc`, the JSON object below, with the primary key (`project_id`, `id`) in a STRICT table. The server writes them by itself, with no model: at each interval set in the [notification settings](#phone-notification-settings) it lists the results recorded in the window across the project's tasks (not archived tasks, drafts, or the guide's sample card). A window with no results writes nothing.

Each `doc` is one JSON object:

```json
{"id":"s-20261102T110000Z","dismissed":false,"from":"2026-11-02T10:00:00Z","to":"2026-11-02T11:00:00Z","results":[{"taskId":3,"version":2,"title":"Added the export button","at":"2026-11-02T10:12:00Z"}]}
```

| Field | Rule |
| --- | --- |
| `id` | `s-` and the end of the window as `YYYYMMDDTHHMMSSZ`, so a window written twice is stored once (the same `id` replaces its row). |
| `dismissed` | `false` when written, and optional: a document without it reads as `false`. The trash action in the UI sets it to `true`. |
| `from`, `to` | The window, as UTC RFC 3339 with second precision. A result belongs to it when `from < at <= to`. The next window of a project starts where its newest stored summary ends, so a restart never reports a result twice. |
| `results` | One entry per result recorded in the window, oldest first: `taskId`, the result's `version` (so the web UI can link to that result; a summary written before it was recorded has none and links to the task's results as a whole), the result's `title` (see [Results](#results)), and `at`, the time it was recorded. |

The rows are a permanent record: no row is ever removed, and dismissing a summary only sets `dismissed` in its document.

A project keeps at most 10 summaries listed (a fixed limit, with no setting). Each time the server writes a summary, it takes stock: it counts the project's summaries that are not dismissed, newest first by `to`, and sets `dismissed` on every one beyond the newest 10. This is the same change as the trash action, so nothing is removed. The list also returns at most the newest 10 that are not dismissed, even when more rows exist. A change takes the project's write lock and changes the rows in one database transaction (a row whose document cannot be read is kept as it is). The list reads the rows each time. A document is listed when it has `id`, `from`, `to`, and `results`, and a row that cannot be read is skipped. Every write adds one to the project's summary counter, the key `<projectId>/notify` in `board_revisions`, in the same transaction. It is separate from the board's counter, so the server announces `changed` with a `messages` resource (the project ID) and the `summary` facet, and a client reads the list again, without the project being loaded again (see [Notifications](../concepts/notifications.md)). The code is `src/business/store/notify.rs`; the schedule is `src/server/push_delivery/summary.rs`.

## Messages set aside

A person can set a question or a request aside from the lists of the Messages screen, with the swipe or the trash button. The IDs are kept in the project document `set_aside`, one row of the `board_project_docs` table in `agboard.db` (see [Project documents](#project-documents)), as `{"ids": ["Q-3", "Q-7"]}`. Setting a message aside only adds its ID there: the message record is never changed, so the history and the references of cards stay as they are, and an answer an agent has not taken in yet still reaches the agent. A question that waits for an answer cannot be set aside, and neither can a request that is still open: the route withdraws an open request, and stops a plan that is going on, before it adds the ID (see `POST …/messages/{messageId}/set-aside` in the [web API](./web-api.md)). A request set aside stays out of the open list in every state, so a stopped plan does not come back while its outcome is listed. A set-aside message is left out of the lists and of their pages, and the row is written under the project's write lock. An unreadable document counts as empty. Like the summaries, a change of the document adds one to the key `<projectId>/notify` in `board_revisions`, which sends `changed` for the project's `messages` resource with the `summary` facet. The code is `src/business/store/notify/set_aside.rs`.

## Phone notification settings

Which notifications the phone receives are saved in the row `notification_settings` of `app_documents` in `agboard.db`. Like the preferences, it belongs to the application: it is written only by `PUT /api/notification-settings`, is not in `shared/`, and a save replaces the row in one transaction.

```json
{
  "formatVersion": 1,
  "revision": 4,
  "kinds": { "results": true, "questions": true, "history": false, "summary": true },
  "summary": { "intervalMinutes": 60 }
}
```

| Field | Rule |
| --- | --- |
| `formatVersion` | Always `1`. Any other value, an unknown field, a missing required field, or a malformed document is read as the defaults, and the next save replaces the row. |
| `revision` | `0` when nothing is saved, and goes up by one with each save. |
| `kinds` | Four switches: `results` (a result was recorded, intermediate or final), `questions` (a decision request is waiting), `history` (a history entry was added), and `summary` (a periodic summary was recorded). The defaults are `results` and `summary` on, `questions` and `history` off. A saved row keeps its own choices; only a missing or unreadable row reads as these defaults. All off is allowed. A row saved before `summary` existed has no `kinds.summary`, and it reads as on. |
| `summary.intervalMinutes` | How often the server records a [periodic summary](#periodic-summaries): `0` (off, nothing is recorded), `30`, `60`, `120`, or `240`. The default is `60`. A row saved before summaries existed has no `summary` group, and it reads as `60`; the row is not rewritten until the next save. Any other value makes the group read as the default. |

A save sends the `kinds` group with all of its fields, the `summary` group, or both. The last save wins, and there is no conflict check. The file holds no secret.

The code that sends the notifications reads the saved value with `NotificationSettingsStore::load()` in `src/server/notification_settings/`, which returns the defaults when the row cannot be used. The module's `Default` is the single definition of the defaults. A save does not announce itself on the events stream: the settings dialog reads the value each time it opens.

## Display preferences

The saved language and color theme live in the row `preferences` of `app_documents` in `agboard.db`. The row belongs to the application: it is written only by `PUT /api/preferences`, from the PC or through the ngrok entrance, never by hand. It is not in `shared/`, so a project backup does not include it. A save reads and replaces the row in one transaction, and a failed write leaves the old row as it was.

```json
{
  "formatVersion": 1,
  "revision": 4,
  "locale": "ja",
  "theme": {
    "mode": "dark",
    "accent": "teal"
  }
}
```

| Field | Rule |
| --- | --- |
| `formatVersion` | Always `1`. Any other value, an unknown field, or a malformed document is read as the defaults, and the next save replaces the row. |
| `revision` | `0` when nothing is saved, and goes up by one with each save. |
| `locale` | `en` or `ja`. The default is `en`. |
| `theme.mode` | `light` or `dark`. The default is `light`. |
| `theme.accent` | One of the 12 accents: `blue`, `sky`, `cyan`, `teal`, `green`, `lime`, `yellow`, `orange`, `red`, `pink`, `purple`, `gray`. The default is `blue`. |

The progress table reads the row too: `agboard progress --json` and the hook add `locale` to the table whenever a language is saved, English included, so an agent writes board content in that language (see [Hook, progress, and wait output](./agent-output.md#progress-table)). Like the README language, this is a read of the row alone; the server need not run, and a missing or invalid row simply leaves the field out.

A save changes only the fields it sends; the others keep their saved values. The last save wins, and there is no conflict check. The preferences hold no secret, and the row never holds a token, a passcode, or a session.

## Task records and snapshots {#task-records-and-snapshots}

The CLI, web API, and hook share one camelCase task representation: the task record's metadata (including `results`, always present as an array) plus `history`, `description`, `body`, `acceptance`, `acceptanceError`, the displayed `updatedAt`, `resultPlans` and `resultPlansError`, and `epic` (`{id, name, color}` or `null`). The derived fields are `agentStatus` (the stored run state, never replaced by waiting); `awaitingAnswer` (a boolean, true while the task refers to an open question or its `questions` frontmatter cannot be read, for any assignee and lane, and false for an archived task); `questionIds` (the task's `questions`), `questionsError` (whether that frontmatter is invalid), and `openQuestionIds`; and `pendingRequestId`, `pendingReason`, and `pendingChoices`, taken from the open question with the smallest ID while `awaitingAnswer` is true (otherwise `null` and empty). `pendingRequestId` holds that question's ID, such as `Q-12`, which is what the board sends when it answers. `requestAnswers` never appears in history.

- A snapshot returns `project`, `version`, `cursor`, `epics`, `tasks` (each with full history), and `problems` from a single read. The CLI snapshot also includes `nextTaskId`; CLI snapshots and the hook include `fetchedAt`.
- The project list returns `projects` (id, name, createdAt) and `catalogVersion`, without tasks.
- `ls --all-projects --json` returns `catalogVersion` and one snapshot per project, sorted by name, each with its own cursor.

`problems` report format defects: `[{ "file": "projects/<id>/tasks/12/TASK.md", "field": "acceptance[1].text", "reason": "The text must not be empty." }]`. `field` is `frontmatter`, `acceptance[<index>].<key>`, `questions`, `history`, or `history[<index>].<key>` for a task file, or the field of a message record; `file` is relative to `shared/`; `reason` is English. How defects affect reads and writes is described in [Storage and consistency](../concepts/saving-and-recovery.md#when-files-are-invalid).

## First-run guide

- The `onboarding` row of `app_documents` in `agboard.db`: `{ "formatVersion": 2, "status": "unseen" | "completed" | "skipped" }`. Any other version is unsupported, and a save replaces the row in one transaction. See [saving and recovery](../concepts/saving-and-recovery.md).
- Task record field `onboardingSample`: `{ "runId": "<32 lowercase hex>", "ordinal": 1 | 2 }`. Written only by earlier releases, on their guide's sample cards. Nothing writes it now; it is still read and kept as it is.
- <a id="plan-request-id"></a>Task and epic record field `planRequestId`: the request (`Q-<n>`) whose planning session created the card or epic. It is written with the item when it is created, read from the connection of the session that runs the command, and never changed. A card or epic created any other way (by a person, on the screen, by a card's run, or by any command outside a planning session) has none. The request's detail, the outcome recorded when the plan ends, and the card a request that goes on to implementation starts all read this key; no item is credited to a plan by its number or by when it was created.
- Task record field `releaseNotesVersion`: a version name. Written only on the Backlog card that creating that version issues for the release work; absent on every other card. It is the key that finds this card when the same version is added again, so no second card is made, and the key that decides whether finishing the card advances the release version. `releaseCompletedAt` (a timestamp) is written on the card's first Done and keeps later completions from moving the release version.

## Files that setup writes {#agent-settings}

`agboard setup` keeps no record of its own. Each agent's plugin list says what is installed, and these files outside the data area are the only ones it changes:

| File | Change |
| --- | --- |
| `$CODEX_HOME/config.toml` (normally `~/.codex/config.toml`) | The data folder is added to `sandbox_workspace_write.writable_roots`, only with `workspace-write` and no permission profile. |
| `$CODEX_HOME/rules/agboard.rules` | Created with `prefix_rule(pattern=["agboard"], decision="allow")` when it does not exist. Not written under full access. |
| `$CLAUDE_CONFIG_DIR/settings.json` (normally `~/.claude/settings.json`) | The data folder is added to `permissions.additionalDirectories`. |

- Each changed file is first backed up next to itself as `<file>.agboard-backup…`, with the original file's access rights. A new file is created owner-only.
- Codex's hook trust is stored by Codex itself, under `hooks.state` in its configuration, through `codex app-server`.
- The installed plugin lives where each agent keeps its plugins; agboard does not write there.
- `agboard update` changes none of these files.

## Folder bindings

A folder binding maps a real folder to a ProjectId so the hook and `agboard progress` know which project a working folder belongs to. It is stored only in the machine-local data area, never in the shared area or tracked files: the `bindings` row of `app_documents` in `agboard.db` holds `{formatVersion, bindings: [{projectId, folder}]}`. A row that does not follow this format is `file_invalid`, never taken as empty. Changes to the bindings take the `bindings` write lease (see [Locks](../concepts/saving-and-recovery.md#locks)). Because it stores the ProjectId, it follows renames and never moves to a re-created project with the same name. The nearest bound ancestor folder wins. Missing folders, broken bindings, and deleted ProjectIds are explained errors.

A card's git worktree belongs to the card's project too, so the hook and `agboard` find the project from inside it, but it is not written to the `bindings` row. It follows from the worktree's row in `board_worktrees`: a row in `worktree` mode whose state is neither `removed` nor `failed` counts as a bound folder of its project (`src/system/worktree/folders.rs`). A worktree stops resolving as soon as its removal is finished, whichever path finished it, and it is never taken for the project's own folder.

## Project docs

`shared/projects/<project-id>/docs/` is the project's document folder. It belongs to the user, not to the board: its files have no format, no `formatVersion`, and no fields, and Agent Board never validates them.

- **Created with the project.** `project create`, and `init` when it creates the project, build `docs/` inside the new project's temporary folder, with a `README.md`, before the folder is renamed into place. The README is English or Japanese, following the app's language in the `preferences` row of `agboard.db` (`ja` gives Japanese; anything else, English). Its text is in `src/business/docs/templates/`.
- **Filled in at startup.** `serve` creates `docs/` and its README for every project that has no `docs/` folder. A folder that exists is left alone, so a README the user deleted stays deleted. A failure here is skipped, because a missing folder reads as an empty tree.
- **Deleted with the project.** `project rm` removes the whole project folder, `docs/` included. Nothing is kept aside. `init` on an existing project resets only `tasks/` and `epics/`, so `docs/` stays.
- **Not board data.** The watcher ignores everything under `docs/`, and the files are not part of the project's `version` (see [Change notifications](../concepts/notifications.md)). Editing them never sends `changed`.
- **Read only through the Docs routes.** The tree lists folders and files; the file route reads `.md` and `.mdx` files of at most 2 MiB in UTF-8; the image route serves PNG, JPEG, WebP, GIF, AVIF, and SVG up to 10 MiB. No route writes a file; people edit the files in their own editor, which **Open in editor** starts for them. See [Web API](./web-api.md#project-docs).
- **Served as stored.** A file read returns the bytes on disk, with no change to line endings, a BOM, the final newline, or the front matter. Its `revision` is `sha256:` and the hex SHA-256 of those bytes.
