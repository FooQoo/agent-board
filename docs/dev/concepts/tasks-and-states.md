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

A task's lane says where the work is; its run state says what the agent is doing about it. Not every combination is valid:

| Assignee | Lane | Valid run states |
| --- | --- | --- |
| ai | backlog | idle only |
| ai | todo | idle only |
| ai | doing | idle, running, paused |
| ai | done | idle only |
| human | any (including backlog) | idle only |

- **Idle** means the task is not being worked on by an agent. This bullet describes the stored value, which a card the board does not run still uses; for a card the board runs, the state is derived from the scheduler ([Derived run state](#derived-run-state)). **Running** is self-reported, not liveness monitoring, with one exception: when the board launches the session of a card, it moves a Todo card to Doing and writes no run state: the state of a card the board runs is derived from the run (see [Runs started from the board](./agents.md#runs-from-the-board)). A stored Running value is not reset automatically, apart from tasks run through an agent connection: such a task goes back to waiting when its connection has been inactive for too long, is replaced, or ends with its session. An agent does not change it just because a session it started by hand began. **Paused** (`paused`) is a task in Doing whose run is stopped. A task becomes Paused when a question is asked or linked, or when a person pauses it, or when an agent pauses its own Running task because the stale-running reminder flagged it and the agent is not working on it. An agent uses `state <id> paused` for nothing else.
- `running` and `paused` exist only for an AI task in Doing; every other task is `idle`. a task's record stores `idle`, `running`, or `paused`. Any other value, including `ran` and `awaiting_answer`, makes the record invalid like any unknown value.
- **Awaiting answer** is not a run state. It is a derived flag, `awaitingAnswer`, that is true when the task refers to a project question that has no reply yet, or to a message file that cannot be read. It applies to any assignee, any lane (Backlog and Done included), and any run state; archived tasks are excluded. It never overwrites `agentStatus`: readers derive it from the task's `questions` (see [Messages](./history-and-decisions.md#messages)), and the UI shows it over the run state label. The agent may continue other tasks meanwhile.
- **Backlog** (`taskStatus: backlog`) holds settled plans that must not be started yet. It means "do not start": a Backlog task is always Idle, and nextTasks, the hook, and automatic Done only consider Todo and Doing. See [Backlog and send](#backlog-and-send).
- Invalid combinations are never saved. A draft task is Idle in any lane.

How operations move a task between states:

- **Create** puts the task in Todo, Idle, at the end of the lane, and records a creation entry. Without a body, the product writes an empty `acceptance` and an empty body; a supplied body must pass frontmatter validation.
- **Lane move** requires `actor`; `reason` is optional. The task goes to the end of the target lane. A real move keeps the task's open questions and resets the run state to Idle when the task enters Doing or leaves Doing (to any lane), so a task moved into Doing starts Idle. A task that is already in Doing and is only reordered keeps its state. A real move appends history and updates `taskStatusChangedAt`. Moving to the same lane changes nothing. Automatic Done also sets Idle.
- **Run state change** requires `actor` and keeps the lane. `state` applies to an AI task in Doing. The only changes allowed are Idle to Running, Running to Paused, and Paused to Running; any other change is refused with `invalid_state_change` (for example Running to Idle or Idle to Paused). A value other than `idle`, `running`, or `paused`, such as `ran` or `awaiting_answer`, is refused with `invalid_value`. An agent may change a Running task to Paused with `--reason` saying why it stopped; the stale-running reminder is the only case where the skill tells it to, and it resumes with `state <id> running`. An AI change to Running is refused with `questions_unanswered` while the task waits for an answer. Questions are asked with `message ask`, which also pauses a Running task in Doing in the same save; `message link` does the same when it attaches a task (see [Messages](./history-and-decisions.md#messages)). Moving the lane or archiving keeps the task's questions and references. Re-reporting the same state is not a change.
- **Automatic resume.** When an agent takes in an answer (`message accept <Q-id> --actor ai`, or `message ask` and `message wait` returning an answered result, which accept it), each AI task in Doing that refers to that question, is Paused, is not a draft, and refers to no other open question goes back to Running in the same save when the task has no agent or its agent has an active connection that has shown activity within `STALE_RUN_SECONDS`. When the assigned agent has no such connection, the task stays Paused and no resume entry is written. The history entry is generated and localized: "Resumed after the answers to Q-1." (several IDs are joined with ", "). The pause that a question causes records "Waiting for the answers to Q-1."
- **Doing back to Todo.** An agent cannot move a task from Doing back to Todo: `mv <id> todo --actor ai` on a Doing task is refused with `human_only` ("moving a task from Doing back to Todo is for a person only."). A person may. An agent finishes a task by moving it to Done.
- **Edit** changes only the title, body, and acceptance conditions; the assignee never changes. CLI `--desc`/`--desc-file` take the whole file but keep the history and the `questions` refs of the latest stored `TASK.md`; those two keys in the input are ignored, so a task that refers to an open question stays awaiting an answer. `epic edit --document-file` replaces the whole `EPIC.md` text. The web UI sends `body` and `acceptance`, applied to the latest file under the lock.
- **Epic membership** sets or clears `epicId`; only real changes append history. People can change it on draft and archived tasks.
- **Delete** removes the task folder. The web UI deletes only archived tasks; the CLI asks for terminal confirmation.

Ordinary updates are last-write-wins: there is no content check or edit lock. Only answers, AI writes to a person's drafts, writes to archived tasks, and bulk-archive targets are validated against the latest task record under the write lock.

### Derived run state

For a card the board runs, `agentStatus` is not read from the card file: it is derived from what the scheduler knows about the card's newest run (`agboard.db`: the work item, its attempts, the wait reason, the dispatch, the reservations, and the run's `board_runs` row). The code is `derive_run_state` in `src/domain/run_state.rs`; `src/system/runs/state/` reads the facts with one query. An AI card of an epic that is in Doing follows the epic's run instead, when that run is newer than the card's own (`run_of_card` in `src/system/runs/state/facts.rs`, with the run keys of `epic_runs`): the cards the run has taken up are the ones in Doing, so the lane and the run are the facts and nothing is stored for it. The epic's cards in Todo keep their own state. While the newest run of a card or of its epic is open (waiting to start or in a session), the card counts as run by the board (`is_board_managed` in `src/domain/rules/board_run.rs`). `src/system/runs/state/` reads the runs for that check, and a database it cannot read fails the check instead of letting a report through; a database that does not exist yet has no runs. When the run is over, a run state reported after its last fact, by a person or by a session outside the board, shows instead of the run's ending (`reported_after` in `src/domain/run_state.rs`). A lane move stores Idle and is no report, so a card moved after a failed run still shows why the run stopped. A card the board does not run (a person's card, a draft, an archived card, a card in Backlog or Done, or a manual or external session) keeps its stored value, except that a card outside Doing and Todo reads as Idle.

The state stays one of three values, and a separate reason says why. Every reason code is stable, so screens and automatic recovery can rely on it. The board never writes the stored value of such a card, and while its run is open, `agboard state` and the web endpoint do nothing for it and both succeed with `managedByBoardRun: true` (one function, `runtime::run_state::report`, decides it under the save lock), a run that ends or is stopped adds no line to the card, and `nextTasks` skips a card whose run is queued, waiting for a retry, or waiting for an answer (`startable` is false).

| State | Reason | Meaning |
| --- | --- | --- |
| Idle | `not_run` | The card has no run. |
| Idle | `queued` | The run was accepted and waits to start. |
| Idle | `slot_wait` | The run waits for a free session slot of its agent. |
| Idle | `workspace_wait` | The run waits for its workspace to be released. |
| Running | none | The provider process lives, in a turn or between turns. |
| Running | `stalled` | Nothing was recorded for the stall time: no history entry, edit, commit in the run's folder, or acceptance progress. |
| Paused | `awaiting_answer` | The session waits for a person's answer. |
| Paused | `stopped_by_person` | A person stopped the run; a note or a new run resumes it. |
| Paused | `retry_wait` | The start failed; `retryAt` is the retry time. |
| Paused | `rate_limited` | The provider's usage limit holds the run until `retryAt`. |
| Paused | `auth_required` | The provider needs a person to sign in first. A new wait reason, kept apart from `retry_exhausted`. |
| Paused | `failed` | The run failed and no retry is left (`retry_exhausted`, or an exit that was not clean). |
| Paused | `ended_unmet` | The run ended normally but the card is not done. |
| Paused | `denied` | The run ended after the provider denied an operation; `detail` names it. |

The stall time is 30 minutes, and `AGBOARD_STALL_MINUTES` changes it for the server. `board_runs.started_at` and `state_changed_at` give the `since` time.

Every reader gets a card's state from one source:

- One function derives the states of a project's cards: `derive_cards` in `src/system/runs/state/overlay.rs`, which picks each card's run with `run_of_card` and applies `derive_run_state`.
- One rule says which state a card shows: `shown_state` and `shown_since` in `src/domain/run_state.rs`. A card the board runs (`source` is `scheduler`) shows the derived state; any other card shows the value in its file. The Summary, a card view (`apply_states`), and `TaskView::effective_state` all use it.
- The server sweeps every card with a run after each round of the scheduler's worker and at least every two seconds, keeps the result in memory (`src/server/run_state_cache.rs`), and announces a change with the `runState` facet. The Summary, the `run` event of a card's detail, and the resume note read that cache, so the board and a card's detail show the same state, a list costs no query, and the Summary's `version` and `ETag` include the states.
- A command line process (`agboard ls` and `show`, the hook, the progress table) and the server's own reads of a card before it acts on it open `agboard.db` read-only and call the same function on a fresh read of the facts (`src/system/runs/state/view.rs`). When the database cannot be opened, they show the stored value.

Whether a run waits for a session slot comes from the same check the scheduler makes before it claims a run: `agent_full` in `src/system/runs/state/facts.rs` reads the agent's `maxSessions` from the registry (`FileStore::session_limit`) and counts the sessions that hold a slot. An archived agent keeps its limit, so a run queued before its agent was archived waits for a slot and then starts, and holds no other run up. An agent the registry does not have sets no limit. The run of an epic shows a slot wait the same way.

The reason is the answer to why a run stopped, and automatic recovery reads it: a failed, stalled, denied, or unmet-conditions stop is retried in the saved session, and a usage limit or a missing sign-in hands the card to another agent when one can run it; the bounds, the ledger, and the question raised when the board gives up are in [Automatic recovery](./agents.md#automatic-recovery).

A Summary or `agboard` task carries `runState`: `state`, `reason`, `detail` (when it names something), `since`, `retryAt`, `startable`, and `source` (`scheduler` or `stored`). `agentStatus` and `agentStatusChangedAt` of the same task hold the derived state and its time. `startable` is true when a session may take the card up: it is false while the card runs, waits to start, waits for a retry or an answer.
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
- The `BUG` and `ENHANCEMENT` epics cannot be deleted, even with no tasks (`epic_open_ended`); `delete_epic` refuses them before anything else, and their detail panel has no delete button. An epic referenced by any task, archived ones included, cannot be deleted (`epic_in_use`). The web UI deletes an epic from the epic editor through `DELETE .../epics/{epicId}`; the CLI uses `epic rm`.
- A new project starts with the default epics `BUG` and `ENHANCEMENT`. They are ordinary epics: they can be edited and deleted. `default_epics_seeded` in the project's row is set once the project has been offered them, so a deleted default epic is not created again. `serve` offers them once to a project that does not have the flag yet.
- Epics have no managed acceptance conditions. Reference conditions are ordinary Markdown in the body; the API rejects `acceptance` input for epics.
- An epic is complete when it has at least one card and every card is Done or archived. Nothing is stored: the Summary's epic `progress` counts already say it (`done + archived == total`, with `total` above 0), and the web UI derives the **Complete** mark from them in `web/src/features/epics/summary/epicComplete.ts`, so a card that moves back or a new card reopens the epic by itself. The epic has no planned results of its own; a wrap-up pull request belongs to the last card's plan. The progress table lists only Todo and Doing cards and drops an epic with none, so a complete epic is not in it. Archiving stays a person's action. The epic's run lives as long as the epic is not complete in this sense and still has a card the run does (an AI card that is not a draft and not in Backlog), whichever card becomes Done or moves; its worktree and its log stay until the worktree is removed (see [Running an epic](./agents.md#epic-series)).
- An epic runs in one session. The run belongs to the epic, not to a card (a key in `epic_runs`), with one worktree and one branch, and the cards of the epic share that session. The epic has no agent of its own: the agent is a field of each card, and starting or changing the epic's run gives every open AI card of the epic the same agent (see [Running an epic](./agents.md#epic-series)).
- `waves` is a YAML list in the `EPIC.md` frontmatter in which every item is one wave: a task ID (`24`) or task IDs joined by commas (`26,25`; spaces after commas and quotes are accepted). Nested lists are not accepted. Duplicates across waves, non-positive IDs, empty items, and invalid types are errors. Writing drops empty waves. IDs that are no longer members are hidden and dropped on the next save, and a wave that becomes empty is dropped; unlisted members follow in creation order. Changing the waves does not count as editing a Done task. Lane positions never carry the order.
- A wave starts only when every task of the earlier waves is Done. `nextTasks` holds back a Todo task while any non-archived task of an earlier wave of its epic is not Done; archived tasks are ignored, tasks that no wave lists are never held back, and an unreadable order gates nothing. Stalled Doing work is still offered as `resume`.
- The open-ended epics, `BUG` and `ENHANCEMENT` (`is_open_ended_epic` in `src/domain/open_ended_epic.rs`, mirrored by `isOpenEndedEpic` in `web/src/shared/model/openEndedEpic.ts`), keep no order: `nextTasks` never holds their cards back, the start of a card run is never refused with `blocked_by_order` (`order_blocker` in `src/server/epic_order.rs`), the board shows no waiting badge on them, and the card details offer the card's own run and log instead of the epic's (see [Start from a card](../../guide/watch/epics.md#start-from-a-card)). Their saved `waves` still order the progress table and an epic run, which the CLI and the server keep. They are also never listed in `epicsToClose`.

## Drafts

A draft is a task or epic a person is still writing. `draft` is `null` (a normal task) or `"human"` (a person is writing it in the browser, an edit lock). The stored field is described in [Shared files](../reference/files.md). Drafts never expire, and automatic Done skips every draft. There is no AI draft: a plan an agent proposes is a Backlog task (see [Backlog and send](#backlog-and-send)).

- A task or epic an agent creates (CLI `add` and `epic add`) has `draft: null`. What a person creates is `null`, or `human` when the browser creates it as a draft.
- The preview enters a person's draft at its first real change: `PUT /tasks/{id}/draft` with `draft: "human"` for a task, and `PATCH /epics/{id}` with `draft: "human"` for an epic. Only a task that is not Running can become a draft; Running is refused with `invalid_state_for_draft`. A real change appends history but not `updatedAt`. Entering or leaving an epic draft does not change `updatedAt` either. A client of an earlier version that sends `draft: "ai"` is accepted and the value is treated as `null` (the edit lock is released); creating a task with `draft: "ai"` is refused.
- A `human` draft: CLI `edit`, `mv`, `state`, and `history add` check `draft` under the write lock and fail with `task_is_draft`; CLI `epic edit` and `epic edit --waves` fail with `epic_is_draft`. Reads, `add`, `epic attachment`, and membership changes are not affected. The web `PATCH` on an epic does not refuse a draft.
- Web editing accepts only draft tasks. With `finalize`, the body, title, `draft: null`, and a history entry are committed as one pair. Discard sends `discard: true` with `draft: null` instead, and the history records `Discarded draft changes.` An epic has no history, so its discard is only `draft: null` on `PATCH /epics/{id}`.
- The product cannot stop direct edits of a draft's `TASK.md`; the README and the agent skill tell agents not to.

## Backlog and send

The Backlog lane holds settled plans that must not be started yet; it means the same as "do not start". Plans are corrected through chat or requests to the AI; there is no Backlog-specific editing, and normal card editing is unchanged. A Backlog epic's record has `formatVersion: 2`; a task record is `formatVersion: 3` whether or not it uses the Backlog (see [Saving and recovery](./saving-and-recovery.md#format-versions-and-the-draft-mark)).

- **Create.** `agboard add ... --actor ai --backlog` creates a card in the Backlog; an agent uses it for a request for the plan only. Without `--backlog` an agent's `add` creates an ordinary Todo task (open questions make it Awaiting answer). `epic add` has no lane: an agent's epic is an ordinary epic, and a plan-only epic is one whose cards are created with `--backlog --epic <ID>`.
- **Send.** A person, or an agent on the user's instruction, sends Backlog to Todo: `agboard mv <id> todo --actor human|ai [--force]` for one card (there is no separate `send` command), and `agboard epic send <EPIC-ID> --actor human|ai [--tasks 1,2] [--force] [--reason TEXT]` for a whole epic or selected cards, in one all-or-nothing save. The web routes are `POST /tasks/{id}/send` and `POST /epics/{epicId}/send` (see [Web API](../reference/web-api.md)); the web UI sends from the Backlog lane, a card's details, and an epic's details (see [Server and UI](./server-and-ui.md)). The skill has an agent send only when the user told it to and record that in `--reason`; `--force` from an agent gets `human_only`. A card sent to Todo is put at the end of Todo. `mv` applies these rules only when it moves a card from the Backlog to Todo; a card already out of the Backlog is moved like any other, and the send route changes nothing for it, so a retry is safe. A card a person is editing (`draft: human`) cannot be sent (`task_is_draft`). The history records `A person sent the task to Todo.` or `An agent sent the task to Todo.`, followed by the `--reason` when one was given.
- **One card goes alone.** The send of one card moves only that card, from the board (a drag, the swipe, or the details' button: `POST /tasks/{id}/send`, `FileStore::send_task`) and from `agboard mv <id> todo` (through the move) alike: both end in `FileStore::send_task_locked` in `src/business/tasks/send.rs`.
- **The epic goes with a selection.** When a person sends selected Backlog cards to Todo from the board, the other Backlog cards of the same epics move with them, in the same save: `POST /tasks/send` takes the card IDs and answers every card that moved. A card without an epic goes alone. A draft epic, a card a person is editing, an archived card, and cards in Doing or Done are not pulled along. Each card that came along gets one history entry, `It moved to Todo as part of the epic's series.`, and they take the end of Todo in Backlog order. The epic send route moves only the cards it names. The reason of an epic send is checked in `FileStore::send_epic` for the screen and the command line alike. The code is `send_tasks_with_epics` in `src/business/tasks/send_group.rs`.
- **What an AI card needs.** An AI card needs at least one acceptance condition before it leaves the Backlog or starts: a send to Todo, a move to Doing (including a reopen from Done), and a creation straight in Todo (`add` without `--backlog`, the board's create, a simple request) are refused with `acceptance_required` (409) and write nothing. When the card has no final result plan, the same save adds the default one (`RP-<n>`, "A report of what was made (1 to 3 lines)", final) in the card's language; the acceptance conditions are never filled in. The Backlog keeps saving and editing a card with neither, and a person's card needs neither. A card already in Todo or Doing without a condition is not repaired: it keeps running, and the next move to Doing is refused. The check is `ready_text` in `src/business/tasks/ready.rs`, called by `send_task_locked`, `send_epic`, `send_tasks_with_epics`, `move_task`, and `create_task_locked`; the run start (`mark_board_run_started`) leaves such a Todo card where it is. The web UI shows the refusal as a notice that names the missing condition (see [Board](../../guide/watch/board.md)).
- **Open questions.** A plan with open questions is refused with `send_with_open_questions` (409; the message lists the question IDs) until the person confirms with `--force` (CLI) or `ack: true` (API). After the send the question stays and the card is Awaiting answer until it is answered. Awaiting answer applies in the Backlog too, so a plan with open questions already shows it before the send.
- **Moves.** An agent's `mv` and `state` on a Backlog card fail with `task_in_backlog`. A person's move to Todo, from the CLI or the Web, is a send; a move to Doing or Done is allowed for a person too and follows the rules of a send (open questions need `--force` or `ack`, a card in editing is refused). An agent never moves a Backlog card to Doing or Done; its only way out of the Backlog is the send. `agboard mv <id> backlog --actor human` takes an unstarted Todo card (Idle, no results) back to the Backlog; an agent gets `human_only`.
- **Agent surfaces.** nextTasks, the hook, auto-Done, and the progress table candidates ignore the Backlog. A Backlog card in an epic still keeps later waves waiting, because it is not Done. The epic's `progress` has an optional `backlog` count, left out when 0.
- **Rules in one place.** The rules for a send are in `src/business/tasks/send.rs`; the CLI's `mv <id> todo` and the Web send route both end in its `send_task_locked`, and its `check_sender` and `open_questions` refuse an agent and an unconfirmed plan with open questions, for the task or for every card the epic send would move.
- The product cannot stop direct edits of a draft's `TASK.md`; the README and the agent skill tell agents not to.

## Archive

- Archiving keeps the lane, `draft`, `epicId`, and position; sets the run state to `idle`; keeps the task's question references; and updates `updatedAt`. The lane and `taskStatusChangedAt` do not change. Web archive and restore record the fixed reasons `Archived by user.` and `Restored by user.`
- Restoring places the task at the end of the lane it was archived from. The run state stays `idle`, so the lane and the state are always a valid pair under the work model. The phone's archive list restores through the same `POST …/tasks/{id}/restore` as the PC.
- Normal snapshots, `ls`, and the hook return unarchived tasks only; `show ID` also shows archived ones. Writes to archived tasks fail with `task_archived`, but their images remain readable. The archive list is sorted by `archivedAt`, newest first, with the higher task ID first for equal times and tasks without a readable `archivedAt` last. `GET …/archive` sorts with `sort_archived_newest_first` (`src/business/store/reader/snapshot.rs`), and the web UI applies `sortArchivedNewestFirst` (`web/src/features/tasks/api/read.ts`) again, so the PC list and the phone's list share one order.

## Planned versions

A project lists versions as files and can name one of them as its release version, and a task can be planned for one version. The plan is optional; a task without one gets the release version only when it enters Todo (see below). The versions are the `*.md` files directly inside `docs/release/` of the project's Docs, the project keeps its release version in its row of `board_projects`, and each task keeps `plannedVersion` in its `TASK.md` frontmatter. See [Planned versions](../reference/files.md#planned-versions) for the layout, the order, and the format of a version name.

- The planned version of each task, the `plannedVersion` key of its `TASK.md`, is the source of truth; a person can edit it by hand. It is set per task or for every task of an epic in one call, and one epic can hold tasks of different versions.
- Assigning the release version stores its name at that moment. Changing the project's release version later moves no task.
- A task that enters Todo without a plan is planned for the release version of that moment, in the same save as the move or the create: the send of one card, a person's send of a selection, an epic's send (`send_task_locked`, `send_tasks_with_epics`, `send_epic`), a move back to Todo (`move_task`), and a create straight in Todo (`create_task_locked_with`), unless the create removed the plan on purpose (`--unplanned`) or the description names one. A task that has a plan keeps it, a project without a release version leaves it unplanned, and a refused operation or a retry on a task already in Todo plans nothing. The helpers are `current_release` and `plan_release_in` in `business/versions/names.rs`.
- A change appends one ordinary history entry in the same save, which records the version before and after and the time, so a later reader can tell which tasks left a version and when. Setting the version a task already has changes nothing, so a retry adds no entry.
- The operations (`set_task_planned_version`, `set_epic_planned_version`, `add_version`, `set_release_version`) run under the project's write lock like other writes. Setting a version never changes the assignee, lane, run state, position, or acceptance conditions. It is the one field that stays open on a Done or archived task, for an AI as well as a person (every other edit of a Done task stays read-only for an agent, and an edit that combines a version change with another change on a Done task is refused as a whole); an AI cannot change a person's draft. The bulk epic operation still skips archived and Done tasks.
- The Summary carries `project.versions`, `project.releaseVersion`, and each task's `plannedVersion` (see [Web API](../reference/web-api.md#summary-and-detail)). Adding or removing a version file by hand, or editing `plannedVersion` in `TASK.md`, reaches the board like any other file change.

## Ordering and time

- On the desktop board, on the phone, and in the CLI, the Backlog, Todo, and Doing sort by ascending position and Done by descending position, so the card that reached Done last is on top (a move puts a card at the end of its new lane). The web UI keeps these rules in one place, `web/src/shared/model/lanes.ts`, with the lane order. Completion order is never inferred from history. API `tasks` come in ID order; the UI sorts them for display. Epics sort by EPIC-ID.
- Stored and JSON times are UTC strings in exactly `YYYY-MM-DDTHH:MM:SSZ`; offsets (even `+00:00`) and fractional seconds are rejected. The CLI displays local time of the machine, the UI that of the browser, as `MM/DD HH:mm`.

## Agent Board work state

The Agent Board core stores work in a shared SQLite database. Epic membership is scoped
to a project and its canonical workspace path. A work item stores its board lane
and work phase in separate fields. Native planning and execution sessions have
separate rows, and each attempt records its own state. For example, a planning
session can be running while its epic remains in Backlog. Opening the database
after a restart preserves the relationships and the recorded states.

The existing Agent Board board continues to read its own file store.

## Agent Board scheduler and workspace leases

The scheduler atomically claims authorized top-level work whose referenced documents pass
integrity checks. A card's run reads its agent from the card when it is claimed, and a run without a card (an epic's run or a request's planning run), or one the board hands to another agent than the card's, keeps the agent chosen when it was queued; the claim records it on the dispatch.
The claim transaction counts unreleased dispatches for that pair and reads the agent’s
current `maxSessions` from its registry. Planning and execution share those slots. An unknown
stop retains a slot, and an execution paused safely for a question frees its slot while
retaining its workspace lease.

The workspace check also applies to overlapping directories and Git worktrees.

Runs that wait for a free slot, and retries that are due, start in the order of their cards
on the board at that moment, not in the order they were queued. A run copies its card's place
into `work_items.rank` when it is queued, and nothing updates that copy, so the sweep reads each
card's `position` again when it lists the runs to start (`in_board_order` in
`src/system/scheduler/order.rs`), as it reads the card's agent. A person who reorders the cards
while their runs wait reorders their starts too. A run without a card of its own (an epic's run
or a request's planning run), and a run whose card cannot be read, keeps the rank copied when it
was queued.

See [agent settings](../../guide/delegate/agents#choose-the-tool) for how to set the limit
and where queued runs show its reason.
