# Tasks and states

What a project and a task are, which lane and run-state combinations are valid, and how the Backlog, epics, drafts, and archiving fit in. For every field, see [Shared files](../reference/files.md).

## Projects

A project is a unit of work with a name and an immutable **ProjectId**, a 32-character lowercase hexadecimal string generated at creation. Each project owns exactly one board; there is no cross-project board and no moving or copying tasks between projects.

- A name is 1 to 50 Unicode scalar values after trimming, on one line, and unique by exact, case-sensitive match. Project lists are sorted by name.
- Rename and `init` keep the ProjectId. A deleted ProjectId is never reused, so a project re-created with the same name is a different project.
- Task IDs, lane positions, and EPIC-IDs are scoped to a project. The target project is never inferred from omission, the working folder, or the web selection.
- `nextTaskId` starts at 1 and only increases, even across deletion and `init`. A number reserved by a failed creation stays unused.
- `init` keeps the ID, name, and `nextTaskId`, and empties the project's tasks and epics. Deleting a project removes its whole folder and touches no other project.

Change detection uses three values. `version` is computed from one project's source files and has no order. `catalogVersion` does the same for the project list. A `cursor` (`f1:<ProjectId>:<version>`) is what a snapshot reports for one project; it follows the same ProjectId across renames and never transfers to another project.

## Lanes and run states

A task's lane says where the work is; its run state says what the agent reported about it. Not every combination is valid:

| Assignee | Lane | Valid run states |
| --- | --- | --- |
| ai | backlog | idle only |
| ai | todo | idle only |
| ai | doing | idle, running, paused |
| ai | done | idle only |
| human | any (including backlog) | idle only |

- The run state is what the agent last reported with `agboard state <id> idle|running|paused`, stored as it is in the task's record. The board never derives it, never expires it, and never checks that the agent is alive. A card's run state is the agent's own report, not a live check.
- **Idle** means no agent reports working on the task. **Running** means the agent reported that it works on it. **Paused** means the task is in Doing and the agent reported that it stopped. The Skill has the agent pause a task when it stops before the work is finished, and when the stalled-task reminder of the progress table flags a Running task the agent is not working on.
- `running` and `paused` exist only for an AI task in Doing; every other task is `idle`. Any other stored value makes the record invalid like any unknown value.
- **Backlog** (`taskStatus: backlog`) holds settled plans that must not be started yet. A Backlog task is always Idle, and `nextTasks`, the hook, and automatic Done only consider Todo and Doing. See [Backlog and send](#backlog-and-send).
- Invalid combinations are never saved. A draft task is Idle in any lane.

How operations move a task between states:

- **Create** puts the task in Todo (or the Backlog with `--backlog`), Idle, at the end of the lane, and records a creation entry. Without a body, the product writes an empty `acceptance` and an empty body; a supplied body must pass frontmatter validation. `agboard add --batch <FILE|->` creates many already-planned tasks in order through the same create; the whole JSON is checked before the first write, and a refused task stops the batch and the error names the tasks created before it (see [Planned tasks and inventory](../../guide/delegate/inventory)).
- **Lane move** requires `actor`; `reason` is optional. The task goes to the end of the target lane. A real move resets the run state to Idle, so a task moved into Doing starts Idle and a task moved to Todo or Done is Idle. A real move appends history and updates `taskStatusChangedAt`. Moving to the same lane changes nothing. Automatic Done also sets Idle.
- **Run state change** requires `actor` and keeps the lane. `state` applies to an AI task in Doing. The only changes allowed are Idle to Running, Running to Paused, and Paused to Running; any other change is refused with `invalid_state_change` (for example Running to Idle or Idle to Paused). Re-reporting the same state is not a change. The code is `check_run_report` in `src/domain/rules/run_report.rs`, called by `set_agent_status` in `src/business/store/ops/run_state.rs`.
- **Inventory.** `agboard inventory --file <FILE|->` applies many updates in one call through the same operations as `edit`, `history add`, `mv`, and `state`. Within an item, the text, the planned version, and the history note come first, then the lane, then the run state; a move to Done comes last and takes no run state. Every task must exist before anything is written, and a refused item stops the run. The code is `src/cli/commands/inventory.rs`.
- **Doing back to Todo.** An agent cannot move a task from Doing back to Todo: `mv <id> todo --actor ai` on a Doing task is refused with `human_only`. A person may. An agent finishes a task by moving it to Done.
- **Edit** changes only the title, body, and acceptance conditions; the assignee never changes. CLI `--desc`/`--desc-file` take the whole file but keep the history of the latest stored `TASK.md`; a `history` key in the input is ignored. `epic edit --document-file` replaces the whole `EPIC.md` text. The web UI sends `body` and `acceptance`, applied to the latest file under the lock.
- **Epic membership** sets or clears `epicId`; only real changes append history. People can change it on draft and archived tasks.
- **Delete** removes the task folder. The web UI deletes only archived tasks; the CLI asks for terminal confirmation.

Ordinary updates are last-write-wins: there is no content check or edit lock. Only AI writes to a person's drafts, writes to archived tasks, and bulk-archive targets are validated against the latest task record under the write lock.

## Epics and waves

An epic is a management unit that groups tasks and sets their work order. Its details (`EPIC.md`) are Markdown notes on its goal, scope, and decisions. A task belongs to at most one epic. The task's `epicId` is the only record of membership; the epic keeps no list of its tasks.

| Field | Rule |
| --- | --- |
| `id` | EPIC-ID: 1 to 64 characters matching `[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*`. Lowercase input is uppercased. Immutable. |
| `name` | 1 to 100 characters after trimming, one line. |
| `color` | `#RRGGBB`, uppercased. Random at creation when omitted. |
| `draft` | `null` or `"human"`, as for a task. A person's draft epic (`human`) is refused by CLI `epic edit` and `--waves` with `epic_is_draft`. Member tasks and `epic attachment` are not affected. An epic has no lane; `progress` has an optional `backlog` count. |
| `document`, `body` | The whole `EPIC.md` text, frontmatter included (0 to 100,000 characters), and the body without frontmatter. |
| `waves`, `wavesError` | The member tasks in work order as waves (a list of task ID lists), and whether reading the stored order failed. |

- Tasks store only `epicId`; the label color and name are resolved when read.
- A new project starts with the default epics `BUG` and `ENHANCEMENT`. `default_epics_seeded` in the project's row is set once the project has been offered them, and `serve` offers them once to a project that does not have the flag yet. They can be edited but not deleted, even with no tasks (`epic_open_ended`); `delete_epic` refuses them before anything else, and their detail panel has no delete button.
- An epic referenced by any task, archived ones included, cannot be deleted (`epic_in_use`). The web UI deletes an epic from the epic editor through `DELETE .../epics/{epicId}`; the CLI uses `epic rm`.
- Epics have no managed acceptance conditions. Reference conditions are ordinary Markdown in the body; the API rejects `acceptance` input for epics.
- An epic is complete when it has at least one card and every card is Done or archived. Nothing is stored: the Summary's epic `progress` counts already say it (`done + archived == total`, with `total` above 0), and the web UI derives the **Complete** mark from them in `web/src/features/epics/summary/epicComplete.ts`, so a card that moves back or a new card reopens the epic by itself. The progress table lists only Todo and Doing cards and drops an epic with none, so a complete epic is not in it. Archiving stays a person's action.
- `waves` is a YAML list in the `EPIC.md` frontmatter in which every item is one wave: a task ID (`24`) or task IDs joined by commas (`26,25`; spaces after commas and quotes are accepted). Nested lists are not accepted. Duplicates across waves, non-positive IDs, empty items, and invalid types are errors. Writing drops empty waves. IDs that are no longer members are hidden and dropped on the next save, and a wave that becomes empty is dropped; unlisted members follow in creation order. Changing the waves does not count as editing a Done task. Lane positions never carry the order.
- A wave starts only when every task of the earlier waves is Done. `nextTasks` holds back a Todo task while any non-archived task of an earlier wave of its epic is not Done; archived tasks are ignored, tasks that no wave lists are never held back, and an unreadable order gates nothing. Stalled Doing work is still offered as `resume`. The board marks a waiting card from the same order (`order_blockers` in `src/server/epic_order.rs`).
- The open-ended epics, `BUG` and `ENHANCEMENT` (`is_open_ended_epic` in `src/domain/open_ended_epic.rs`, mirrored by `isOpenEndedEpic` in `web/src/shared/model/openEndedEpic.ts`), keep no order: `nextTasks` never holds their cards back and the board shows no waiting badge on them. Their saved `waves` still order the progress table. They are never listed in `epicsToClose`.

## Drafts

A draft is a task or epic a person is still writing. `draft` is `null` (a normal task) or `"human"` (a person is writing it in the browser, an edit lock). The stored field is described in [Shared files](../reference/files.md). Drafts never expire, and automatic Done skips every draft. There is no AI draft: a plan an agent proposes is a Backlog task (see [Backlog and send](#backlog-and-send)).

- A task or epic an agent creates (CLI `add` and `epic add`) has `draft: null`. What a person creates is `null`, or `human` when the browser creates it as a draft.
- The preview enters a person's draft at its first real change: `PUT /tasks/{id}/draft` with `draft: "human"` for a task, and `PATCH /epics/{id}` with `draft: "human"` for an epic. Only a task that is not Running can become a draft; Running is refused with `invalid_state_for_draft`. A real change appends history but not `updatedAt`. Entering or leaving an epic draft does not change `updatedAt` either.
- A `human` draft: CLI `edit`, `mv`, `state`, and `history add` check `draft` under the write lock and fail with `task_is_draft`; CLI `epic edit` and `epic edit --waves` fail with `epic_is_draft`. Reads, `add`, `epic attachment`, and membership changes are not affected. The web `PATCH` on an epic does not refuse a draft.
- Web editing accepts only draft tasks. With `finalize`, the body, title, `draft: null`, and a history entry are committed as one pair. Discard sends `discard: true` with `draft: null` instead, and the history records `Discarded draft changes.` An epic has no history, so its discard is only `draft: null` on `PATCH /epics/{id}`.
- The product cannot stop direct edits of a draft's `TASK.md`; the README and the agent Skill tell agents not to.

## Backlog and send

The Backlog lane holds settled plans that must not be started yet; it means the same as "do not start". Plans are corrected in the agent's chat; there is no Backlog-specific editing, and normal card editing is unchanged. A Backlog epic's record has `formatVersion: 2`; a task record is `formatVersion: 3` whether or not it uses the Backlog (see [Saving and recovery](./saving-and-recovery.md)).

- **Create.** `agboard add ... --actor ai --backlog` creates a card in the Backlog; an agent uses it for a request for the plan only. Without `--backlog` an agent's `add` creates an ordinary Todo task. In a batch, a task with `"backlog": true` goes to the Backlog. `epic add` has no lane: a plan-only epic is one whose cards are created with `--backlog --epic <ID>`.
- **Send.** A person, or an agent on the user's instruction, sends Backlog to Todo: `agboard mv <id> todo --actor human|ai` for one card (there is no separate `send` command), and `agboard epic send <EPIC-ID> --actor human|ai [--tasks 1,2] [--reason TEXT]` for a whole epic or selected cards, in one all-or-nothing save. The web routes are `POST /tasks/{id}/send` and `POST /epics/{epicId}/send` (see [Web API](../reference/web-api.md)); the web UI sends from the Backlog lane, a card's details, and an epic's details. The Skill has an agent send only when the user told it to and record that in `--reason`. A card sent to Todo is put at the end of Todo. `mv` applies these rules only when it moves a card from the Backlog to Todo; a card already out of the Backlog is moved like any other, and the send route changes nothing for it, so a retry is safe. A card a person is editing (`draft: human`) cannot be sent (`task_is_draft`). The history records `A person sent the task to Todo.` or `An agent sent the task to Todo.`, followed by the `--reason` when one was given.
- **One card goes alone.** The send of one card moves only that card, from the board (a drag, the swipe, or the details' button: `POST /tasks/{id}/send`, `FileStore::send_task`) and from `agboard mv <id> todo` (through the move) alike: both end in `FileStore::send_task_locked` in `src/business/tasks/send.rs`.
- **The epic goes with a selection.** When a person sends selected Backlog cards to Todo from the board, the other Backlog cards of the same epics move with them, in the same save: `POST /tasks/send` takes the card IDs and answers every card that moved. A card without an epic goes alone. A draft epic, a card a person is editing, an archived card, and cards in Doing or Done are not pulled along. Each card that came along gets one history entry, `It moved to Todo as part of the epic's series.`, and they take the end of Todo in Backlog order. The epic send route moves only the cards it names. The code is `send_tasks_with_epics` in `src/business/tasks/send_group.rs`.
- **What an AI card needs.** An AI card needs at least one acceptance condition before it leaves the Backlog or starts: a send to Todo, a move to Doing (including a reopen from Done), and a creation straight in Todo are refused with `acceptance_required` (409) and write nothing. When the card has no final result plan, the same save adds the default one (`RP-<n>`, "A report of what was made (1 to 3 lines)", final) in the card's language; the acceptance conditions are never filled in. The Backlog keeps saving and editing a card with neither, and a person's card needs neither. A card already in Todo or Doing without a condition is not repaired, and its next move to Doing is refused. The check is `ready_text` in `src/business/tasks/ready.rs`, called by `send_task_locked`, `send_epic`, `send_tasks_with_epics`, `move_task`, and `create_task_locked`. The web UI shows the refusal as a notice that names the missing condition (see [Board](../../guide/watch/board.md)).
- **Moves.** An agent's `mv` and `state` on a Backlog card fail with `task_in_backlog`. A person's move to Todo, from the CLI or the web, is a send; a move to Doing or Done is allowed for a person too and follows the rules of a send. An agent never moves a Backlog card to Doing or Done; its only way out of the Backlog is the send. `agboard mv <id> backlog --actor human` takes an unstarted Todo card (Idle, no results) back to the Backlog; an agent gets `human_only`.
- **Agent surfaces.** `nextTasks`, the hook, automatic Done, and the progress table candidates ignore the Backlog. A Backlog card in an epic still keeps later waves waiting, because it is not Done. The epic's `progress` has an optional `backlog` count, left out when 0.
- **Rules in one place.** The rules for a send are in `src/business/tasks/send.rs`; the CLI's `mv <id> todo` and the web send route both end in its `send_task_locked`.

## Archive

- Archiving keeps the lane, `draft`, `epicId`, and position; sets the run state to `idle`; and updates `updatedAt`. The lane and `taskStatusChangedAt` do not change. Web archive and restore record the fixed reasons `Archived by user.` and `Restored by user.`
- Restoring places the task at the end of the lane it was archived from. The run state stays `idle`, so the lane and the state are always a valid pair. The phone's archive list restores through the same `POST …/tasks/{id}/restore` as the PC.
- Normal snapshots, `ls`, and the hook return unarchived tasks only; `show ID` also shows archived ones. Writes to archived tasks fail with `task_archived`, but their images remain readable. The archive list is sorted by `archivedAt`, newest first, with the higher task ID first for equal times and tasks without a readable `archivedAt` last. `GET …/archive` sorts with `sort_archived_newest_first` (`src/business/store/reader/snapshot.rs`), and the web UI applies `sortArchivedNewestFirst` (`web/src/features/tasks/api/read.ts`) again, so the PC list and the phone's list share one order.

## Planned versions

A project lists versions as files and can name one of them as its release version, and a task can be planned for one version. The plan is optional; a task without one gets the release version only when it enters Todo (see below). The versions are the `*.md` files directly inside `docs/release/` of the project's Docs, the project keeps its release version in its row of `board_projects`, and each task keeps `plannedVersion` in its `TASK.md` frontmatter. See [Planned versions](../reference/files.md#planned-versions) for the layout, the order, and the format of a version name.

- The planned version of each task, the `plannedVersion` key of its `TASK.md`, is the source of truth; a person can edit it by hand. It is set per task or for every task of an epic in one call, and one epic can hold tasks of different versions.
- Assigning the release version stores its name at that moment. Changing the project's release version later moves no task.
- A task that enters Todo without a plan is planned for the release version of that moment, in the same save as the move or the create: the send of one card, a person's send of a selection, an epic's send (`send_task_locked`, `send_tasks_with_epics`, `send_epic`), a move back to Todo (`move_task`), and a create straight in Todo (`create_task_locked_with`), unless the create removed the plan on purpose (`--unplanned`) or the description names one. A task that has a plan keeps it, a project without a release version leaves it unplanned, and a refused operation or a retry on a task already in Todo plans nothing. The helpers are `current_release` and `plan_release_in` in `src/business/versions/names.rs`.
- A change appends one ordinary history entry in the same save, which records the version before and after and the time, so a later reader can tell which tasks left a version and when. Setting the version a task already has changes nothing, so a retry adds no entry.
- The operations (`set_task_planned_version`, `set_epic_planned_version`, `add_version`, `set_release_version`) run under the project's write lock like other writes. Setting a version never changes the assignee, lane, run state, position, or acceptance conditions. It is the one field that stays open on a Done or archived task, for an AI as well as a person (every other edit of a Done task stays read-only for an agent, and an edit that combines a version change with another change on a Done task is refused as a whole); an AI cannot change a person's draft. The bulk epic operation still skips archived and Done tasks.
- The Summary carries `project.versions`, `project.releaseVersion`, and each task's `plannedVersion` (see [Web API](../reference/web-api.md#summary-and-detail)). Adding or removing a version file by hand, or editing `plannedVersion` in `TASK.md`, reaches the board like any other file change.

## Ordering and time

- On the desktop board, on the phone, and in the CLI, the Backlog, Todo, and Doing sort by ascending position and Done by descending position, so the card that reached Done last is on top (a move puts a card at the end of its new lane). The web UI keeps these rules in one place, `web/src/shared/model/lanes.ts`, with the lane order. Completion order is never inferred from history. API `tasks` come in ID order; the UI sorts them for display. Epics sort by EPIC-ID.
- Stored and JSON times are UTC strings in exactly `YYYY-MM-DDTHH:MM:SSZ`; offsets (even `+00:00`) and fractional seconds are rejected. The CLI displays local time of the machine, the UI that of the browser, as `MM/DD HH:mm`.
