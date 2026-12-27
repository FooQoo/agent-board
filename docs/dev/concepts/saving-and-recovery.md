# Saving and recovery

Several agents, the CLI, the web server, and text editors may touch the same files at once. This page explains how Agent Board keeps the files consistent and what happens when something goes wrong. If you are debugging a failure, also read [Troubleshooting](../troubleshooting.md).

## Where the state lives {#where-the-state-lives}

The state the board manages is kept in `agboard.db`, one SQLite database in the data area. The documents that people and agents read and write directly stay as files in `shared/`.

- **In the database:** each project's row, every task's state, every epic's fields, each project's periodic summaries, the app's settings, the remote devices and Web Push state, the folder bindings, and the hook's per-session state and inventory clock. No JSON file is read or written for them.
- **In files:** `TASK.md` (a task's body, acceptance, and history), `EPIC.md`, attachments and images, and each project's `docs/`.

The [Lamp](./server-and-ui.md#lamp) board is not board data and is not in the database. The server keeps it in memory; when the server stops it writes the cards to `lamp-board.json` in the data area (readable by the owner only), and the next server reads the file back, if it was saved within the last 10 minutes, and removes it.

The database runs in WAL mode with `synchronous=FULL`. A change that touches several records and files is one write transaction: the records are written in it, and each file is reserved as a file write intent that is applied after the commit (see [The database commit point and file write intents](#file-intents)). Operations on one project are kept apart by the project's write lease (see [Locks](#locks)).

Because WAL needs file locks and shared memory that only a local disk gives reliably, the data area must be on a local disk. Sharing it through a sync tool (Dropbox, iCloud Drive, and the like) or keeping it on a network drive is not supported: two machines writing the database can damage it, and a sync tool can copy the database without its `-wal` file.

To back up, stop the server with `agboard stop`, then copy `agboard.db` and `shared/` together; restore them together before the server starts again. The user-facing steps are in [Data and backups](../../guide/operations/data.md#back-up-and-restore).

## Locks

| Lock | Scope | Used for |
| --- | --- | --- |
| The write lease `project/<id>` | One project | Every CLI and web write: a task's or epic's record, the project's row, `TASK.md`, `EPIC.md`, and the periodic summaries. |
| The write lease `bindings` | The data area | Changes to the folder bindings. |
| `lifecycle.lock` | The data area | Held by `serve` from start to exit so only one server runs (see [Server and web UI](./server-and-ui.md#starting-and-stopping-serve)). |
| `autostart.lock` | The data area | Taken by a command that starts the server, and handed to that server until it is ready, so commands started together start only one. A command waits up to 40 seconds for it. |

- A write lease is a row of `app_write_leases` in `agboard.db` (`src/foundation/database/lease.rs`), taken in a short write transaction and deleted when the operation ends. The row records the holder's process ID and fingerprint, so a lease whose process is gone (or whose process ID now belongs to another process) is taken over by the next writer, and a crash never leaves a project locked. `lifecycle.lock` and `autostart.lock` are standard file locks.
- A writer waits up to **5 seconds** for the project lease, then fails with `database_busy` (exit code 1) and changes nothing. Agents may simply retry.
- Under the lock a writer re-reads the latest files, changes only what it needs, and replaces each file by renaming a temporary file written in the same folder.
- A task's lock is held from reading the latest record and Markdown until the save is committed and any pending file writes are finished. Public task reads, snapshots, and version computation read both under the same lock, so they never see a half-saved task. Internal reads during a state update do not take the lock again.
- When the server index is involved, locks are taken in the order index, then project. State updates release the project lock before updating the index and notifying.
- **Direct edits take no lock.** An editor that saves `TASK.md` or `EPIC.md` is not coordinated with the CLI; the last save wins. Board files have no revision-number conflict detection; only [project docs](#project-docs) do.

Task writes keep two SHA-256 digests in the task's record. `contentDigest` covers the exact `TASK.md` bytes, and `acceptanceDigest` covers the ordered IDs and texts of the last valid acceptance list. A task without an acceptance digest uses its first valid list as the baseline. If the current list is invalid, the previous digest is kept and the validation error prevents automatic Done.

When the file bytes change outside the store, reconciliation checks the digests under the project lock. Backlog and Todo accept direct edits. For Doing and Done, a change to the acceptance list sets `externalEdit` and adds a history entry when review first becomes pending. Edits to the body, other metadata, and checkbox states leave the acceptance digest unchanged. Automatic Done stays paused while review is pending, until a person confirms the current file.

## Saving a task

A task's state and its history must never disagree. The state is one row of the `board_tasks` table in `agboard.db`; the body, acceptance, and history are `TASK.md`. A save commits both through one SQLite write transaction (`BEGIN IMMEDIATE`, see [The database commit point and file write intents](#file-intents)):

1. Under the project lock, read the latest record and `TASK.md` and compute the new contents.
2. In one write transaction, compare each target with the content the save expected (records in the database, files on disk), write the task record into `board_tasks`, and record a file write intent in `board_file_writes` for `TASK.md`. **The commit of this transaction is the commit point.**
3. After the commit, apply each intent (a temporary file in the same folder, renamed over the target) and delete its row.
4. Update the index and notify. Responses and `changed` notifications happen only after commit.

Recovery follows from the commit point:

- A failure before the commit changes nothing: the record and the file keep their old content.
- After the commit, a crash leaves the intents behind. Before the next save in that project, the pending intents are rolled forward: a file that still has the expected old content is replaced, and a file that already has the new content only has its row removed.
- If a person edited the file in between, so that it matches neither the old nor the new content, the save is refused with `file_error` and nothing is overwritten. The error is reported until the file is resolved by hand.
- Pending intents never count toward `version` or `cursor`.

Everything that changes a task goes through this path: state changes, draft toggles, epic changes, archive, restore, automatic Done, and `history add`. Each keeps the latest body, acceptance, and unknown frontmatter keys. `history add` checks the AI guards (Done, draft, archive) under the lock and refuses invalid history without changing anything.

When automatic Done finds a task saved before the digests existed, it adds them to the task's record alone, as a batch with no file change, so `TASK.md` keeps its modification time.

### Who writes each file

Each stored file has one writer. Operations call these entry points and never write the files themselves; `tests/write_boundaries.rs` searches the sources and fails when a new direct writer appears.

| File | Its only writer | Notes |
| --- | --- | --- |
| A task's record (`board_tasks`) and `TASK.md` | The task save in `src/business/store/ops/save.rs`, over `src/business/store/transaction/` | Updates commit the record and the file in one database transaction, alone or as part of a batch. Creating and deleting a task folder (`ops/save/folder.rs`) and adding missing digests use the same entry. |
| An epic's record (`board_epics`), `EPIC.md`, and epic folders | `src/business/epics/`, over the same transaction | The record and `EPIC.md` commit together. |
| The project's row (`board_projects`) | `src/business/store/project_rows.rs` | Reserving task numbers and renaming. |
| The periodic summaries (`board_summaries`) | `src/business/store/notify/rows.rs` | Written by the server's summary task under the project's write lease. |
| Task images | `src/business/store/ops/attachment.rs` | Saved apart from the task pair (see below). |
| The release document | `src/business/versions/release_doc.rs` | Written into the project's `docs/release/`. |

`tests/write_boundaries.rs` also checks that only the database layer, the file intents, the project rows, the records, and the summaries write to `agboard.db`.

### Batches

A change that touches several tasks or epics at once, such as sending an epic's Backlog tasks to Todo (`src/business/tasks/send.rs`, `send_group.rs`) or an epic change that rewrites its tasks (`src/business/epics/`), is committed as one batch: one database transaction that compares the expected old content of every target (task and epic records, and files such as `TASK.md` and `EPIC.md`), writes the records, and records a file write intent for each file. Applying the intents after the commit, the recovery, and the refusal to overwrite a hand edit work as for a single task save.

Only a task's record with its `TASK.md`, an epic's record with its `EPIC.md`, and the records and files of one batch, are atomic. `agboard inventory` is not a batch: it applies its items one after another, and a refusal stops it and reports what was applied before. Bulk archive commits task by task. Images are saved separately; if a task save fails after its images were saved, the response states what was saved and the UI keeps the input. A web save of a task composes the whole `TASK.md` from frontmatter and body, validates it, and writes it once; if validation fails nothing is written. Unknown keys are preserved, key order follows the YAML writer, and comments are not preserved.

## Format versions and the draft mark

A task's record must declare `formatVersion: 3`. A Backlog epic's record has `formatVersion: 2`, and the other epic records stay at `formatVersion: 1`; both are read. Any other version is `format_unsupported` (a task record of version 1 or 2 included), and the message says "Only formatVersion 3 is supported". An earlier version of `agboard` cannot read a version-2 file.

`draft` is `null` or `"human"`. A `draft: "ai"` is not a valid value: that task or epic record fails to parse like any other invalid file, so it is reported in `problems`, left out of the board, and never rewritten. Nothing else in the project is affected.

## Creating and deleting

- Creating a task reserves `nextTaskId` under the lock, writes `TASK.md` (with its generated creation entry) and the images into `tasks/.new-<random>/`, inserts the task's row into `board_tasks`, and renames the folder to `tasks/<task-id>/`. If the rename fails the row is deleted again. Creating an epic works the same way: `EPIC.md` goes into `epics/.new-<random>/`, the epic's row is inserted into `board_epics`, and the folder is renamed into place; if the rename fails the row is deleted again. A failure never exposes a half-created task; the reserved number stays unused.
- Deleting a task, from the board or the CLI, moves its folder to `tasks/.deleting-<random>/`, deletes the task's row, and then removes the moved folder, so a failure never leaves a half-deleted task on the board. Deleting an epic does the same: the folder moves to `epics/.deleting-<random>/`, the row is deleted, and the moved folder is removed. A symlinked task folder is refused. When `serve` starts, it removes `.new-` and `.deleting-` folders left by a crash, together with other stale temporary files.
- `init` renames the project's `tasks/` and `epics/` to temporary names before deleting them, keeping the ID, name, and `nextTaskId`.
- `init` and `project rm` delete the named project's data, including archived tasks and images, and nothing else. They also delete the project's task and epic records.
- Bulk archive commits task by task; there is no rollback across tasks.

### Creating a task from a short request

The short request form sends the description, optional epic, and images together through `POST /api/projects/{projectId}/tasks/multipart`. FileStore validates the project, epic, description, and every image under one project lock. Each accepted submission creates a new task; the server does not compare content to recognize retries, so resubmitting after an uncertain network failure can create a second task.

The body is written into a staging directory, `tasks/.new-<random>/` as for any other new task, followed by the image files; the task's row is inserted. One same-filesystem directory rename publishes the complete task. Until that rename, task listing cannot see it. The success response and change notification happen after publication. A failure removes the staging directory; an already-reserved task number may remain unused. This path creates an AI-owned Todo task and keeps the submitted text under a heading in the card's language (`## Original request` or `## 元の依頼`); creating a task with its own metadata, and editing, retain their existing behavior.

## Project docs

Agent Board never writes the files in `shared/projects/<project-id>/docs/`, apart from the `README.md` it puts there when it creates the folder. The Docs dialog only reads them, and the user edits them in their own editor (**Open in editor** starts it, see [Web API](../reference/web-api.md#project-docs)). So the docs have no lock, intent, revision check, or recovery of their own; the editor that writes a file is responsible for it.

The board's data is not affected by the docs either: the watcher reports a change in `docs/` as an SSE `docs` event, without reloading the board, changing the project's `version`, or sending `changed` (see [Change notifications](./notifications.md#the-docs)).

## When files are invalid

The product never repairs files on its own. It reports what is wrong, keeps showing what it can, and refuses writes that would build on a broken file.

| Defect | Effect |
| --- | --- |
| Unreadable file | `file_unreadable` with the relative path; nothing is written. |
| Invalid task record (reported as `task.json`) | That task is left out of `tasks` and listed in `problems`; writes to it fail with `file_invalid`. |
| A task record whose `formatVersion` is not 3, or another file whose version is not 1 or 2 | Listed as `format_unsupported` and left out; the record or file is never converted, deleted, or rewritten. |
| A project folder without a row in `board_projects`, or a row that fails the checks | The whole read of that project fails with `file_invalid`, naming `board_projects/<project-id>`. |
| Unparsable YAML in `TASK.md` | The text after the closing line (or the whole file) is shown as the body, with empty `acceptance` and `acceptanceError: true`. Updates are refused for every actor. |
| Invalid `acceptance` only | Body and history still work. AI moves to Done are refused because unmet conditions cannot be ruled out; people's moves still work. |
| Invalid `history` only | The body and valid acceptance stay readable; history is returned as empty but never saved from that value. Strict reads, updates, and automatic Done are refused. |
| Body format defects | The body is shown as is, with the defect in `problems`. |

While a project has defects, the `serve` index keeps the last good view and returns the defect as an error. Once the file is fixed by hand, the next read shows it normally.

### New task folders {#new-task-folders}

A task exists only if it has a row in `board_tasks`. Placing a `tasks/<task-id>/` folder, even one with a `task.json`, registers nothing: the board does not read that file. The problems of a task are reported with the label `projects/<project-id>/tasks/<task-id>/task.json`, and those of an epic with `projects/<project-id>/epics/<EPIC-ID>/epic.json`; the labels address database records, and there are no such files.

A record that another program wrote straight into the database has no digest. Every save of the board writes the digest of `TASK.md` into the record (`contentDigest`), so a record without one belongs to a task the board has never saved.

- **Registration needs a condition.** Such a task is loaded only when its `TASK.md` lists at least one valid acceptance condition. With `acceptance` left out, `null`, an empty list, or a list that fails the usual checks, the lenient read (`read_task_lenient` in `src/business/store/reader/task.rs`) leaves the task out of `tasks` and lists it in `problems` with the field `acceptance`. Saving one valid condition loads it at the next reload, and the automatic completion pass that runs before each reload writes its digest (`src/business/completion/mod.rs`), so from then on it is a registered task and later edits are judged like any other.
- **Out of scope.** Tasks the board created or saved, from the board, the CLI, or an agent, keep their own creation rules. Removing the conditions of a registered task, or breaking its record, is an edit of an existing task, handled by the table above.

## The first-run guide's state

The first-run guide runs in the web UI. The server keeps one fact for the whole shared directory: whether this data area has already seen the guide. It is stored in the `onboarding` row of `app_documents` in `agboard.db` as `{ "formatVersion": 2, "status": "unseen" | "completed" | "skipped" }`.

`GET /api/onboarding` reads it, and `POST /api/onboarding/seen` with `{ "outcome": "completed" | "skipped" }` records how the guide ended. A later call replaces the earlier outcome, so finishing a replay after a skip records `completed`. Both take the guide lock and save the file atomically.

A file at another version, such as version 1 from earlier releases, is unsupported like any other shared file: both routes fail with the format error, and the file is left unchanged.

## Restarting the server {#restart}

The server keeps nothing of the board in memory that the files and `agboard.db` do not also hold, so a restart loses nothing. When `serve` starts it:

1. Removes temporary files and folders that a crashed save left below `shared/` (`.<name>.tmp-*`, `.new-*`, and `.deleting-*`) once they are older than one hour (`remove_stale_temporaries` in `src/business/store/io.rs`). Source files are never touched.
2. Starts the watcher before the first read, so a change made during the read is read again.
3. Runs the automatic completion pass for every project (`auto_complete_all` in `src/business/completion/mod.rs`), so a task that became eligible while no server ran is moved to Done.
4. Reads back the Lamp cards from `lamp-board.json` when the earlier server saved them within the last 10 minutes.

Pending file write intents need no start-up step: they are rolled forward before the project's next save (see [the next section](#file-intents)). Run states are not touched by a restart: `running` stays as the agent reported it.

## The database commit point and file write intents {#file-intents}

This is the mechanism task saves use (`src/foundation/database/` and `src/business/store/file_intents.rs`). An epic's record and `EPIC.md` are saved the same way, in one transaction: an edit that changes the epic's document, or a change of waves, writes the row and records the file write intent for `EPIC.md`.

A board save is one write transaction in `agboard.db` (`BEGIN IMMEDIATE`). The commit of that transaction is the commit point: before it nothing is visible, and after it the save has happened. A second writer waits up to 5 seconds for the lock and then fails with `database_busy`, the same code as a busy project lock. Connections use `journal_mode=WAL` (set once, when the file is opened), `synchronous=FULL`, and `foreign_keys=ON`.

Every board write transaction also adds one to the project's counter in `board_revisions`, so a reader can tell that the board changed.

Documents stay files (`TASK.md`, with its history frontmatter, and `EPIC.md`); a task's state is its row in `board_tasks`, and an epic's state is its row in `board_epics`. When a save changes a file, the transaction records a file write intent in `board_file_writes` next to the rows it changes: the path relative to `shared/` (never absolute, never containing `..`), the digest of the bytes expected on disk before (none when the file must not exist), and the new bytes with their digest (neither for a delete). The save then continues after the commit:

1. Replace the file with the new bytes: a temporary file in the same folder, synced, renamed over the target, and the folder synced. A delete removes the file and syncs the folder.
2. Delete the intent row.

A crash between the commit and the end of step 2 leaves the intent behind. Recovery rolls it forward, in a write transaction, for each pending intent of a project:

| What is on disk | Recovery |
| --- | --- |
| The new content (or no file, for a delete) | The write already happened; delete the row. |
| The old content (or no file, when none was expected) | Apply the change as the intent says, then delete the row. |
| Anything else | A person or another tool changed the file. Keep the row and fail with `file_error` naming the path. The edit is never overwritten. |

A reader that finds a pending intent for a file uses the intent's bytes as the file's content, so it sees the committed state before recovery has run.

## Failure behavior at a glance

| Situation | What happens |
| --- | --- |
| `serve` is not running, `serve.json` is stale, or a notification is lost | The CLI still succeeds and keeps the save. Changes are picked up from OS events, or when the server starts. |
| `serve` crashed and left `serve.json` | CLI notifications fail to connect and are ignored; the next `serve` overwrites the file. A command that needs the server starts a new one, because the pid is gone or `lifecycle.lock` is free. |
| The pid in `serve.json` is alive and holds `lifecycle.lock` but does not answer | A command that needs the server waits up to 10 seconds, then fails with `board_unavailable` naming the pid and `agboard stop`. It does not start a second server. |
| An automatic server could not start | The command fails with `board_unavailable` that names `serve.log`, or with `local_network_denied` or `port_in_use`. Nothing was saved. |
| The watcher cannot be registered | `serve` exits with an error. |
| The watcher reports an error while running | Every project is reloaded and the error is logged. |
| The OS drops events and asks for a rescan | Every project is reloaded. |
| An editor overwrites a file in place without a temporary file | A half-written body may appear briefly in `problems`, until the event for the finished write triggers a reload. |
| The project lock is busy for more than 5 seconds | `database_busy`; nothing changes; retry. |
| An agent crashes while its task is Running | The task stays Running; the board never derives a run state. The progress table's stalled-task reminder flags it, and the agent or a person reports it again (see [Tasks and states](./tasks-and-states.md)). |
| The data area is on a network drive or in a sync tool's folder | Not supported: OS events may not arrive, and the database can be damaged (see [Where the state lives](#where-the-state-lives)). |

Browser-side failures (lost responses, retries, disconnects) are covered in [Server and web UI](./server-and-ui.md#behavior-on-failure-in-the-ui).
