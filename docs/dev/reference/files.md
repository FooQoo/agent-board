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
| `agentStatus` | The run state the agent reported with `agboard state`: `idle`, `running`, or `paused`. It is stored as reported and never derived. Any other value makes the task record invalid. `running` and `paused` appear only on an AI task in Doing; every other task holds `idle`, and a move to Todo or Done resets it to `idle`. |
| `draft` | `null` or `"human"`. `human` is a draft a person is writing in the browser, an edit lock. Files of earlier versions hold `isDraft`: `true` reads as `human` and `false` as `null`; writing uses `draft` only. For an epic, the CLI `epic edit` refuses a `human` draft with `epic_is_draft`. |
| `plannedVersion` | In `TASK.md` frontmatter: the version the task is planned for, such as `v1.8.0`. Absent means unplanned. See [Planned versions](#planned-versions). |
| `archivedAt` | `null`, or the archive time. |
| `attachments` | ID, name, size, MIME type, and creation time of each image. |
| `results` | The results delivered to the requester, oldest first (`[]` when none). See [Results](#results). |
| `createdAt`, `updatedAt` | Creation time; when read, the later of the record's `updatedAt` and the `TASK.md` modification time. |
| `agentStatusChangedAt`, `taskStatusChangedAt` | Last run-state change and last real lane change. Body edits, progress records, and same-lane operations do not change `taskStatusChangedAt`. |
| `history` | Read from `TASK.md`; stored and returned oldest first. |

The record also carries `requestAnswers`, `simpleRequest`, `agentId`, `assignmentGeneration`, `runConnectionId`, and `planRequestId`, and `TASK.md` may hold `questions`. They belong to the record format and are read and kept as stored; the board does not act on them (see [Task records](#task-records)).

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
  agboard.db
  serve.json
  serve.log
  lamp-board.json
  lifecycle.lock
  autostart.lock
  autostart.paused
  .internal/monitor-connection.lock
```

- JSON is UTF-8, camelCase, two-space indented, with one trailing newline. Unknown fields are rejected.
- `workspace.json` is `{"format":"agboard-files","formatVersion":2}`. Version 2 marks a data area whose projects keep their row in the database; a `workspace.json` of version 1 is `format_unsupported` and is not converted. A task record has `formatVersion: 3`; an epic's record that uses the Backlog has `formatVersion: 2` and the records of other epics stay at `formatVersion: 1`, and both are read. Any other version is rejected with `format_unsupported`, reported, and left untouched. Old AI drafts are converted once, automatically (see [Saving and recovery](../concepts/saving-and-recovery.md#format-versions-and-the-draft-mark)).
- Names starting with `.` are not source files. `README.md` describes the folder and its editing rules; the product writes it at creation.
- Images live in the owner's `assets/`. Bodies reference images as `assets/<attachment-id>.<ext>` (or the older `attachment:<id>`). Images are PNG, JPEG, WebP, or GIF; at most 10 MiB each, 20 per owner, and 50 MiB in total.
- `agboard.db` is the SQLite database of the board; see [The database](#runtime-database). It is machine-local.
- `serve.json` is machine-local. It tells the CLI where the running server listens, so a command can notify it; it never holds a token. `agboard stop` finds the server through it.

  ```json
  {"pid":41235,"port":7461,"started_at":"2026-11-14T03:00:00Z","mode":"auto","idleTimeoutSeconds":1800}
  ```

  `mode` is `auto` for a server a command started and `manual` for `serve` and `serve -d`; a file without it is read as `manual`. `idleTimeoutSeconds` is present only for an automatic server.
- `serve.log` is the output of a server started in the background, by `serve -d` or by a command (owner-only, replaced at every start). An automatic server writes there why it took another port and when it stopped.
- `lamp-board.json` holds the [Lamp](../../guide/watch/lamp.md) board while no server runs. The board lives in the server's memory; when the server stops it writes the cards here (owner-only, written whole under a temporary name and then put in place), and the next server reads them back if the file was saved within the last 10 minutes. It holds what the Lamp hook sends: chat names or folder names, states, tool names, and subagent kinds, never prompts, answers, commands, or file contents.
- `lifecycle.lock` is held by a running server for as long as it runs, so that a second `serve` on the same data area waits or fails.
- `autostart.lock` orders commands that start the server at the same time. `autostart.paused` is left by `agboard stop` so that the hook does not start the server again; a command that waits, `serve`, or `serve -d` removes it. See [Server and web UI](../concepts/server-and-ui.md#starting-and-stopping-serve).
- `.internal/monitor-connection.lock` is held from the read to the save by whoever changes the [remote access settings](#monitor-connection-settings).

`docs/` holds the project's own Markdown documents, which the Docs dialog reads (see [Project docs](#project-docs)).
A project's identity and counters are not a file: they are its row in the `board_projects` table of `agboard.db`, with `id`, `name` (unique, so two projects never share a name), `created_at`, `next_task_id`, `next_question_id`, `default_epics_seeded`, and `release_version` (see [Planned versions](#planned-versions)). `next_question_id` belongs to the row format and is not used. `default_epics_seeded` is `1` once the project has been offered the default epics `BUG` and `ENHANCEMENT`; it is written once, so a default epic that was deleted is not created again. Every change to the row bumps the project's revision in the same transaction (see [Notifications](../concepts/notifications.md)). A project is a folder with a row: a folder without a row fails the project's read, and a row without a folder is not listed. An epic's state is a row in `board_epics` (see [Epic records](#epic-records)).

`EPIC.md` holds the epic's details in Markdown, frontmatter included. Its frontmatter may hold `waves`, the task order as a YAML list in which each item is one wave: a task ID (`566`) or task IDs joined by commas (`569,570,571`). The tasks of one wave can run in parallel, and a wave starts when every task of the earlier waves is Done. The API and `epic show --json` return the whole text as `document`, the text without frontmatter as `body`, and the parsed order as `waves` (a list of task ID lists).

```yaml
waves:
- 566
- 572
- 569,570,571
```

### Epic records {#epic-records}

An epic record holds `formatVersion`, `id`, `name`, `color`, `draft`, `attachments`, `createdAt`, and `updatedAt`. A `planRequestId` key, when present, is read and kept as stored.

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
  "title": "Add the export button",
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
- `requestAnswers`, `simpleRequest`, `agentId`, `assignmentGeneration`, `runConnectionId`, and `planRequestId` belong to the record format. The reader checks and keeps them; a new task writes `requestAnswers: []`, `agentId: null`, `assignmentGeneration: 1`, and `runConnectionId: null`, and leaves the others out. The board does not act on them.

In `TASK.md`, `history` is required (`history: []` is valid). New-task input may omit it or pass an empty list; non-empty history in creation input is rejected. Body and acceptance edits keep the latest history, and `edit --desc-file` never appends. `edit --desc-file` also keeps a stored `questions` list and ignores `history` and `questions` in its input. A direct append may add only `at`/`reason` entries while keeping everything else; the CLI is preferred because it handles time and atomicity.

```yaml
---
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

- **The list.** A project's versions are the file stems of the `*.md` files directly inside `docs/release/` of its Docs folder: `docs/release/v1.8.0.md` lists `v1.8.0`. Subfolders, files with another extension, hidden files, and files whose stem is not a valid version name are ignored (`TEMPLATE.md`, the release template, never lists a version, and `TEMPLATE` cannot be used as a version name), and so are `*.md` files elsewhere in the Docs. The list is sorted naturally, newest first: digit runs compare as numbers, so `v1.10.0` comes before `v1.9.0`, and the CLI and the web API both return that order. Each project's list is its own, and a project lists at most 200 versions.
- **The template.** `docs/release/TEMPLATE.md` is the release-note template. When it is missing, adding a version first writes a standard one: an opening sentence to replace, then `## Changes`, `## Fixes`, `## Breaking changes`, and `## Required update steps`, each holding `None.`. An existing template is read as it is and never rewritten, so a project can edit it.
- **The generated document.** `release doc` and `POST …/release-doc` write the generated block of a version into `docs/release/<version>.md`, between the lines `<!-- agboard:generated:start -->` and `<!-- agboard:generated:end -->`, and keep every other byte of the file. A file without markers gets the block appended; a file with damaged markers is refused (`release_doc_refused`). A new project has an empty `docs/release/` folder, and an existing project gets it when a version is first added or generated. See [Generate a release document](../../guide/reference/cli.md#generate-a-release-document).
- **Adding.** `version add`, `POST …/versions`, and setting a release version that is not listed yet create `docs/release/<version>.md` as a copy of the template, and `docs/release/` when it is missing. Each file is written whole to a hidden temporary file and linked into place, so it appears complete or not at all and never overwrites an existing one: a version that already has its file is already listed and the call answers `changed: false`. The file's content is not board data, so the same file holds the release document. Adding a version does not change the release version.
- **The release-work card.** The same operation issues one Backlog card, assigned to the AI, titled `Release <version>` (`<version> をリリースする` when the board language is Japanese). Its `plannedVersion` is that same version, so the card is planned for the release it documents (the creation history entry records the card as created; no separate planned-version entry is added). Its `TASK.md` frontmatter holds two acceptance conditions, `AC-1` (the release notes in `docs/release/<version>.md` are written from the template) and `AC-2` (the release is published and confirmed to have reached users), and one final result plan, `RP-1` (a report of the published release with a link to it), written in the board language. The body repeats no checklist; it says that the work starts only after a person sends the card to Todo, and that Done moves the release version. The card carries `releaseNotesVersion: "<version>"` in the task record. Before it creates a card, the operation looks for any card, archived ones included, with that key, so adding the same version again, or retrying after a failure, issues no second card. The file is created first and the card second, both under the project's write lock: if the card cannot be created, the version stays listed and adding it again issues the card. Setting a release version issues the card only when it also creates the file. A card whose record cannot be read is skipped, so it never blocks adding a version.
- **The release version advances when the card is Done.** When a card carrying `releaseNotesVersion` reaches Done, by any path (the CLI, the web API, or the automatic Done of met acceptance conditions), and that version is the project's release version, the release version moves to the nearest newer listed version, in the order of the version list. The advance runs in the same write lock as the move and saves the project's row before the card, and the card's history records `Release version moved from <old> to <new>.` (`リリース版を <old> から <new> に進めました。` in Japanese). When no newer version is listed, the release version stays and the history records `Release version stays at <version>: no newer version is listed.` Nothing happens, and nothing is recorded, when the release version is another version, when the card moves to a lane other than Done, or when the card is already Done. Only the card's first completion can move the release version: that completion writes `releaseCompletedAt` in the task record (even when nothing advances), and a card that is reopened and finished again changes nothing, whatever versions are listed by then.
- **The release version.** The project's row may hold `release_version`, a version name, or `NULL`. There is no list of versions in the database. A release version must name a listed version when it is set through the CLI or the API. If its file is removed later, the project keeps the stored name but reads as having no release version: `version ls` and the web API report `releaseVersion: null`, `--release-version` fails with `no_release_version`, and the `current` choice is refused. Nothing is cleared, so adding the file again brings the release version back.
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

## The database {#runtime-database}

`<data-root>/agboard.db` is the SQLite database of the board. It holds each project's row, the state of every task (`board_tasks`) and epic (`board_epics`), the periodic summaries (`board_summaries`), the app-level settings (`app_documents`), and what the agent hook keeps between calls (`app_hook_sessions`). The bodies, epic documents, and history stay in the files above. The database is machine-local and is not part of the shared area, so a backup of `shared/` alone does not include it: copy `agboard.db` together with `shared/` after `agboard stop`.

The schema has one definition, `src/foundation/database/schema.sql`, and the file carries an application id and a `user_version` (`SCHEMA_VERSION` in `src/foundation/database/mod.rs`). The foundation opens the file for every layer: opening a new or empty file creates the whole schema in one transaction and stamps both, then switches the file to `journal_mode=WAL`, which persists in the file. Every connection uses `synchronous=FULL`, `foreign_keys=ON`, and a 5 second busy timeout. On unix the file is created owner-only, and SQLite gives its `-wal` and `-shm` files the same permissions. A process that opens the database keeps one idle connection to it until it exits, so the last connection never closes while the process runs: in WAL mode that close checkpoints the log and tears down the shared memory under a process-wide SQLite lock, which would make every other open in a busy server wait. The change follower opens the file read-write with `query_only` set, because a read-only connection cannot create the `-shm` file. There are no migrations:

- A file that belongs to another application is refused as foreign.
- A file at any other version is refused with an error that names both versions, and is left unchanged. Move it aside, and the next start creates a new one.

A change to the schema edits `schema.sql` and raises `SCHEMA_VERSION`. The tables the board uses:

| Table | Holds |
| --- | --- |
| `board_tasks` | One row per task: `project_id`, `id`, and `doc`, the task's state as one JSON document (see [Task records](#task-records)). Primary key (`project_id`, `id`); a STRICT table. |
| `board_epics` | One row per epic: `project_id`, `id` (the epic ID as text), and `doc`, the epic's state as one JSON document (see [Epic records](#epic-records)). Primary key (`project_id`, `id`); a STRICT table. |
| `board_summaries` | One row per periodic summary: `project_id`, `id` (`s-<window end>`), and `doc`, the summary as one JSON object (see [Periodic summaries](#periodic-summaries)). Primary key (`project_id`, `id`); a STRICT table. |
| `app_documents` | One row per app-level setting: `id` (`preferences`, `notification_settings`, `monitor_connection`, `onboarding`, `remote_devices`, `push_subscriptions`, `push_ledger`, `vapid_key`, or `bindings`) and `doc`, the JSON document of that setting (see [Display preferences](#display-preferences), [Phone notification settings](#phone-notification-settings), [Remote access settings](#monitor-connection-settings), [Registered devices](#registered-devices), [Web Push subscriptions](#web-push-subscriptions), [Push delivery ledger](#push-delivery-ledger), [First-run guide](#first-run-guide), and [Folder bindings](#folder-bindings)). Primary key `id`; a STRICT table. A change reads and replaces the row in one transaction. |
| `app_hook_sessions` | One row per key: `key`, `doc`, and `seen_at` (Unix seconds of the last write). Primary key `key`; a STRICT table. A session key holds what the hook delivered to that agent session, `{version, reminders}` (the last board `version` and the keys of the reminders shown). The key `inventory:<project-id>` holds the time of the project's last [inventory reminder](./agent-output.md#inventory-reminder) in `seen_at`, with `doc` `{}`. A session start prunes the rows not written for seven days. A data area that has no `agboard.db` yet keeps no hook state. |
| `app_write_leases` | One row per write lease that is held: `key` (`project/<id>` or `bindings`), `owner` (a token of the holding operation), `pid` and `fingerprint` (the holding process, to tell whether it is gone), and `acquired_at` (Unix seconds). Primary key `key`; a STRICT table. A row lives only while an operation runs (see [Locks](../concepts/saving-and-recovery.md#locks)). |
| `board_revisions` | One row per project: `project_id` and `revision`, a counter every board write transaction adds one to. A project's summaries have a row of their own, with the key `<project id>/notify` in `project_id`; the follower reads it as a change of the summaries. |
| `board_file_writes` | The file write intents of [saving and recovery](../concepts/saving-and-recovery.md#file-intents), one row per document a transaction is about to replace or delete: `project_id`, `path` (relative to `shared/`, with `/` separators, unique), `old_digest` (hex SHA-256 expected on disk first; `NULL` when the file must not exist), `new_digest` and `new_bytes` (both `NULL` for a delete), and `created_at`. The row lives from the commit until the file is replaced. |

## Inventory reminder time {#inventory-reminder-time}

The hook asks the agent to take stock of the project's Doing tasks about every 30 minutes (see [Hook and progress output](./agent-output.md#inventory-reminder)). The time of the last inventory is one row of `app_hook_sessions` per project, with the key `inventory:<project-id>`, shared by every agent session, so two chats that work on the same project at the same time are not both asked (`src/agent/inventory.rs`).

- The first time the hook sees a project it only creates the row, at the current time; no reminder is added.
- A later tool use claims the interval when the row is at least 30 minutes old: it sets `seen_at` to now and adds the reminder. The read and the write are one immediate transaction, so only one of several sessions that ask at the same moment gets it.
- `agboard inventory` writes the row at the current time, which restarts the 30 minutes.
- Any failure to read or write the row means "not due"; the hook never blocks.

## Remote access settings {#monitor-connection-settings}

Remote access through Tailscale Serve keeps its non-secret settings in the row `monitor_connection` of `app_documents` in `agboard.db`. The row belongs to the application: it is written by the PC settings screen, by `serve`, and by [`agboard setup remote`](../../guide/reference/cli.md#save-the-remote-access-settings), not by hand, and it is not part of the shared area, so it is not backed up with a project. A save replaces the row in one transaction. A command or the server that reads the settings in order to change them also holds the lock file `<data-root>/.internal/monitor-connection.lock` from the read to the save.

```json
{
  "formatVersion": 1,
  "revision": 3,
  "enabled": true
}
```

| Field | Rule |
| --- | --- |
| `formatVersion` | Always `1`. Any other value, an unknown field, or a malformed document makes the settings unreadable (`config_unreadable`); the PC entrance keeps working and saving new settings replaces the row. |
| `revision` | Increases with each save. The settings API uses it to detect a change made on another screen, and a running server uses it to notice a change made by the command line. |
| `enabled` | Whether remote access starts again with the next `serve`. A stop saves `false`. |

The row never holds the phone passcode, a session, or a CSRF token.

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
      "origin": "https://my-pc.example-tailnet.ts.net",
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

- `key` names one occurrence on the board: `result:<version>:<project>:<task>` or `history:<n>:…`. It is also the notification's `tag`.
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
| `dismissed` | `false` when written, and optional: a document without it reads as `false`. `POST …/summaries/{summaryId}/dismiss` sets it to `true`. |
| `from`, `to` | The window, as UTC RFC 3339 with second precision. A result belongs to it when `from < at <= to`. The next window of a project starts where its newest stored summary ends, so a restart never reports a result twice. |
| `results` | One entry per result recorded in the window, oldest first: `taskId`, the result's `version` (so the web UI can link to that result; a summary written before it was recorded has none and links to the task's results as a whole), the result's `title` (see [Results](#results)), and `at`, the time it was recorded. |

The rows are a permanent record: no row is ever removed, and dismissing a summary (`POST …/summaries/{summaryId}/dismiss`) only sets `dismissed` in its document.

A project keeps at most 10 summaries listed (a fixed limit, with no setting). Each time the server writes a summary, it takes stock: it counts the project's summaries that are not dismissed, newest first by `to`, and sets `dismissed` on every one beyond the newest 10. This is the same change as a dismissal, so nothing is removed. The list also returns at most the newest 10 that are not dismissed, even when more rows exist. A change takes the project's write lock and changes the rows in one database transaction (a row whose document cannot be read is kept as it is). The list reads the rows each time. A document is listed when it has `id`, `from`, `to`, and `results`, and a row that cannot be read is skipped. Every write adds one to the project's summary counter, the key `<projectId>/notify` in `board_revisions`, in the same transaction. It is separate from the board's counter, so the server announces `changed` with a `messages` resource (the project ID) and the `summary` facet, and a client reads the list again, without the project being loaded again (see [Notifications](../concepts/notifications.md)). The code is `src/business/store/notify.rs`; the schedule is `src/server/push_delivery/summary.rs`.

## Phone notification settings

Which notifications the phone receives are saved in the row `notification_settings` of `app_documents` in `agboard.db`. Like the preferences, it belongs to the application: it is written only by `PUT /api/notification-settings`, is not in `shared/`, and a save replaces the row in one transaction.

```json
{
  "formatVersion": 1,
  "revision": 4,
  "kinds": { "results": true, "questions": false, "history": false, "summary": true },
  "summary": { "intervalMinutes": 60 }
}
```

| Field | Rule |
| --- | --- |
| `formatVersion` | Always `1`. Any other value, an unknown field, a missing required field, or a malformed document is read as the defaults, and the next save replaces the row. |
| `revision` | `0` when nothing is saved, and goes up by one with each save. |
| `kinds` | The switches the settings screen shows: `results` (a result was recorded, intermediate or final), `history` (a history entry was added), and `summary` (a periodic summary was recorded). The defaults are `results` and `summary` on and `history` off. The group also holds `questions`, which the settings screen does not show and no notification reads; it defaults to off and is kept as saved. A saved row keeps its own choices; only a missing or unreadable row reads as these defaults. All off is allowed. A row without `kinds.summary` reads it as on. |
| `summary.intervalMinutes` | How often the server records a [periodic summary](#periodic-summaries): `0` (off, nothing is recorded), `30`, `60`, `120`, or `240`. The default is `60`. A row without a `summary` group reads it as `60`; the row is not rewritten until the next save. Any other value makes the group read as the default. |

A save sends the `kinds` group with all of its fields, the `summary` group, or both. The last save wins, and there is no conflict check. The file holds no secret.

The code that sends the notifications reads the saved value with `NotificationSettingsStore::load()` in `src/server/notification_settings/`, which returns the defaults when the row cannot be used. The module's `Default` is the single definition of the defaults. A save does not announce itself on the events stream: the settings dialog reads the value each time it opens.

## Display preferences

The saved language and color theme live in the row `preferences` of `app_documents` in `agboard.db`. The row belongs to the application: it is written only by `PUT /api/preferences`, from the PC or through the remote entrance, never by hand. It is not in `shared/`, so a project backup does not include it. A save reads and replaces the row in one transaction, and a failed write leaves the old row as it was.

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

The progress table reads the row too: `agboard progress --json` and the hook add `locale` to the table whenever a language is saved, English included, so an agent writes board content in that language (see [Hook and progress output](./agent-output.md#progress-table)). Like the README language, this is a read of the row alone; the server need not run, and a missing or invalid row simply leaves the field out.

A save changes only the fields it sends; the others keep their saved values. The last save wins, and there is no conflict check. The preferences hold no secret, and the row never holds a token, a passcode, or a session.

## Task records and snapshots {#task-records-and-snapshots}

The CLI, web API, and hook share one camelCase task representation: the task record's metadata (including `results`, always present as an array) plus `history`, `description`, `body`, `acceptance`, `acceptanceError`, the displayed `updatedAt`, `resultPlans` and `resultPlansError`, and `epic` (`{id, name, color}` or `null`). `agentStatus` is the stored run state as the agent reported it. The shape also has `questionIds` (the task's `questions`), `questionsError`, `openQuestionIds`, `awaitingAnswer`, `pendingRequestId`, `pendingReason`, and `pendingChoices`; the board fills none of them except `questionIds` and `questionsError`, so `awaitingAnswer` is always `false`, `openQuestionIds` and `pendingChoices` are empty, and the two pending fields are `null`. `requestAnswers` never appears in history.

- A snapshot returns `project`, `version`, `cursor`, `epics`, `tasks` (each with full history), and `problems` from a single read. The CLI snapshot also includes `nextTaskId`; CLI snapshots and the hook include `fetchedAt`.
- The project list returns `projects` (id, name, createdAt) and `catalogVersion`, without tasks.
- `ls --all-projects --json` returns `catalogVersion` and one snapshot per project, sorted by name, each with its own cursor.

`problems` report format defects: `[{ "file": "projects/<id>/tasks/12/TASK.md", "field": "acceptance[1].text", "reason": "The text must not be empty." }]`. `field` is `frontmatter`, `acceptance[<index>].<key>`, `questions`, `history`, or `history[<index>].<key>` for a task file; `file` is relative to `shared/`; `reason` is English. How defects affect reads and writes is described in [Storage and consistency](../concepts/saving-and-recovery.md#when-files-are-invalid).

## First-run guide

- The `onboarding` row of `app_documents` in `agboard.db`: `{ "formatVersion": 2, "status": "unseen" | "completed" | "skipped" }`. Any other version is unsupported, and a save replaces the row in one transaction. See [saving and recovery](../concepts/saving-and-recovery.md).
- Task record field `onboardingSample`: `{ "runId": "<32 lowercase hex>", "ordinal": 1 | 2 }`. Nothing writes it; a record that holds it is read and kept as it is.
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

## Project docs

`shared/projects/<project-id>/docs/` is the project's document folder. It belongs to the user, not to the board: its files have no format, no `formatVersion`, and no fields, and Agent Board never validates them.

- **Created with the project.** `project create`, and `init` when it creates the project, build `docs/` inside the new project's temporary folder, with a `README.md`, before the folder is renamed into place. The README is English or Japanese, following the app's language in the `preferences` row of `agboard.db` (`ja` gives Japanese; anything else, English). Its text is in `src/business/docs/templates/`.
- **Filled in at startup.** `serve` creates `docs/` and its README for every project that has no `docs/` folder. A folder that exists is left alone, so a README the user deleted stays deleted. A failure here is skipped, because a missing folder reads as an empty tree.
- **Deleted with the project.** `project rm` removes the whole project folder, `docs/` included. Nothing is kept aside. `init` on an existing project resets only `tasks/` and `epics/`, so `docs/` stays.
- **Not board data.** The watcher ignores everything under `docs/`, and the files are not part of the project's `version` (see [Change notifications](../concepts/notifications.md)). Editing them never sends `changed`.
- **Read only through the Docs routes.** The tree lists folders and files; the file route reads `.md` and `.mdx` files of at most 2 MiB in UTF-8; the image route serves PNG, JPEG, WebP, GIF, AVIF, and SVG up to 10 MiB. No route writes a file; people edit the files in their own editor, which **Open in editor** starts for them. See [Web API](./web-api.md#project-docs).
- **Served as stored.** A file read returns the bytes on disk, with no change to line endings, a BOM, the final newline, or the front matter. Its `revision` is `sha256:` and the hex SHA-256 of those bytes.
