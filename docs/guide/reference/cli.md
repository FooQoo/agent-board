---
title: CLI reference
---

# CLI reference

Use the browser to review and edit work, and `agboard` for agent updates and project management. Most commands take an explicit `--project NAME`; the examples use `My project`, so replace it with your project's name and use the task IDs the CLI returns. Run `agboard --help` or `agboard <command> --help` for every option.

## Commands at a glance

| I want to… | Command |
| --- | --- |
| Add a task | `add` |
| Read a task or the board | `show`, `ls`, `snapshot` |
| Move a task or report what an agent is doing | `mv`, `state` |
| List the agents and which are connected | `agent ls` |
| Record a decision that matters later | `history add` |
| Mark an acceptance condition as verified | `acceptance check` |
| Switch between sparring and sleep mode | `mode` |
| Record a decision a subagent made in sleep mode | `decision add` |
| Change a task's text | `edit` |
| Plan tasks for a release | `version`, `edit --planned-version`, `epic plan` |
| Attach images | `attachment` |
| Deliver a result to the requester | `result add`, `result return`, `result ls` |
| Group and order tasks | `epic`, `progress` |
| Manage projects and folders | `project`, `workspace` |
| See what a current spec would cover before any code is read, read files at the commit, check a draft's evidence, save the reviewed spec, and compare a saved spec with the code now | `spec scope`, `spec read`, `spec check`, `spec save`, `spec diff` |
| Open the board in the browser | `open` |
| Get the phone address and passcode, or see the remote access settings | `show remote` |
| Save the remote access settings (ngrok or Tailscale, domain, token) | `setup remote` |
| Run the server and the hook | `serve`, `stop`, `hook` |
| Install and update the Agent Board plugin | `setup`, `update` |
| Give an epic's open cards to another agent (people only) | `epic assign` |
| Manage the board from a chat you approved | `orchestrate` |
| Register an agent tool that speaks ACP | `provider` |
| Delete things (people only) | `rm`, `project rm`, `epic rm`, `init` |

## How a session connects to an agent {#how-a-session-connects}

The board starts every run and connects the session itself; you never connect one by hand. When it runs a task, it opens a connection for the task's agent and gives the session its secret in `AGBOARD_CONNECTION_SECRET`; the board keeps only the secret's digest. A session the board did not start has no connection and cannot write to cards in Doing or later, unless you approve its chat as an orchestrator (see [Manage the board from a chat](#orchestrate)). `agboard agent ls` shows each agent, its roles, its tool (`codex`, `claude-code`, `external:<id>` for a registered provider, or `no tool`), and whether it is connected. The roles read `planning, execution`, `planning`, `execution`, or `no role`. With `--json`, each agent has `roles`:

```bash
agboard --project "My project" agent ls
```

A new AI task, regardless of its epic, is given the first agent with the execution role; when the project has no agent, a first agent is created for it. If agents exist but none has the execution role, the task has no agent until one runs it, and the run fails with `no_agent_for_role` while none has the role. A person's task has no agent. Todo plans remain co-editable, subject to the existing draft and archive rules. Starting an AI task and changing it from Doing onward require a connection for its assigned agent. A missing or ended connection returns `not_connected`, and a different agent `not_assignee`. A session cannot use `--actor human` to bypass these checks. A person can reassign a task; a former assignee's later writes are refused.

When the board's run ends or is stopped, the board revokes the connection and puts the running tasks back to waiting (paused). A session that is killed sends no notice, so a running task whose connection shows no activity for 30 minutes is put back to waiting by the board. The board also puts a running AI task in Doing back to waiting when its history has not been updated for 60 minutes (counted from the later of its start time and its last history entry); the history records the reason once. A task waiting for an answer, handed to another agent, or Done is left alone. The 30-minute reminder to the agent comes first.

## Add and inspect tasks

Add a task and inspect the board:

```sh
agboard --project "My project" add "Write the setup guide" --assignee ai --actor ai
agboard --project "My project" ls --json
agboard --project "My project" show 1 --json
agboard --project "My project" snapshot --json
```

`--assignee` names the owner. `--actor` names who makes the change and controls permissions: use `human` for a person and `ai` for an agent. `snapshot` returns the complete board and history, including epics and any file problems.

`ls --json` gives every task a `usage` field: the tokens and the provider-reported cost of all its runs, or `null` when no run recorded any. `show` prints a **Usage** section for a card that has run, with the total and one line per run (`not recorded` for a run that reported nothing), and `show --json` adds `usage` and `usageByRun` (`[{run, workId, startedAt, endedAt, usage}]`, in the order of the run log). A cost appears only when the provider reported one; the board never estimates it, and a run that reported nothing is not counted as zero. When the board's database cannot be read, the usage is `null` and the commands still succeed. See [Web API](../../dev/reference/web-api.md) for the usage object.

`add` and `edit` can set the epic (`--epic`) and the planned version (`--planned-version`) together with the title and the text. The change is saved at once or not at all: a wrong epic or version leaves the board as it was. The commands that change a task (`add`, `edit`, `rm`, `state`, `epic send`) follow the same rules as the same operation on the board.

## Report work

Report the start of work:

```sh
agboard --project "My project" mv 1 doing --actor ai --reason "Start implementation"
agboard --project "My project" state 1 running --actor ai --reason "Writing and checking the guide"
```

While the board runs a card (its run, or its epic's run, waits to start or is in a session), the run decides the state: `state` succeeds, changes nothing, and answers `managedByBoardRun: true`. Once the run is over, `state` changes the card again and the board shows the reported state. When the board's database cannot be read, `state` fails with `database_error` or `database_busy` instead of guessing. Moves and state changes accept an optional `--reason` of up to 10,000 Unicode characters. A missing or blank reason is generated from the current state. These operations add history by themselves; do not add a second entry for the same change. A question can be up to 5,000 characters, and an answer note up to 2,000 characters.

Record a decision that does not change the column or state but matters later, such as keeping a card in Todo:

```sh
agboard --project "My project" history add 1 --reason "The public wording depends on the result of checking on a real device, so the card stays in Todo until that check is done."
agboard --project "My project" history add 1 --reason-file progress.txt
```

The command assigns the timestamp and applies AI write permissions; it needs no actor, event ID, kind, or time. Write the grounds, the decision, and when known the condition for reconsidering. Reading the list needs no entry, and `result add` records itself. A missing or blank reason produces a default that matches the state. An AI cannot append history to a person's drafts, archived tasks, or Done tasks.

An option that takes text takes the next word as its value only if that word does not start with `-`. A missing value, as in `--reason --json`, is an `invalid_argument` error instead of recording the next flag as the text. To pass text that starts with `-`, such as a Markdown list item, join it to the option with `=` (`--reason="- Checked the links"`) or give it in a file (`--reason-file`, `--text-file`, `--desc-file`, `--document-file`) or on standard input (`--desc -`, `--questions-json -`). A lone `-` is still read as standard input where the option allows it. A whole `TASK.md` or `EPIC.md` starts with `---`, so give it with `--desc-file` or `--document-file`, or on standard input. The options affected are `--reason`, `--text`, `--desc`, `--document`, `--questions-json`, `--title`, `--summary`, and `--link`.

### Deliver a result {#deliver-a-result}

Record the first result the requester can look at, even while the work goes on, and keep working. A result is short text (`--summary`) with an optional heading (`--title`, 1 to 80 characters on one line), optionally with images (`--file`, repeated for several images, up to 20 in the order given) and a link or storage location of the main artifact (`--link`). Without `--final` the result is in progress; `--final` marks the finished one.

If an AI task has all its conditions met but no final result, `agboard progress` and the agent hook list it under `finalResultMissing` so the agent records one. This never blocks or delays automatic Done, and a Done task still accepts its first final result.

```sh
agboard --project "My project" result add 1 --title "First draft" --summary "The first 30 seconds are ready" --link ./out/draft.mp4 --actor ai
agboard --project "My project" result add 1 --summary "Top page capture" --file top.png --actor ai
agboard --project "My project" result add 1 --summary "All screens of the mock" --file 01.png --file 02.png --file 03.png --actor ai
agboard --project "My project" result add 1 --summary "Finished and checked" --final --actor ai
agboard --project "My project" result add 1 --published v1.0.0 --link https://example.com/releases/v1.0.0 --summary "Released" --actor ai
agboard --project "My project" result add 1 --plan RP-2 --summary "The endpoint answers its first request" --link https://example.com/demo --actor ai
agboard --project "My project" result add 1 --plan RP-3 --actor ai
agboard --project "My project" result ls 1
```

`--plan RP-<n>` delivers a result against one of the task's [result plans](../../dev/reference/files.md#result-plans), in any order and without retyping the plan: the title defaults to the plan's content (`--title` overrides it), `--summary` may be left out and then reads as the plan's content, and the result carries the plan's ID as `planId`. A plan counts as delivered while a saved result carries its ID, and `show --json` returns that as `deliveredResultVersion` on each plan (`null` while undelivered). A final plan makes the result final without `--final`; `--final` with an intermediate plan fails with `invalid_value`, and `--final` without `--plan` works as before. An unknown plan ID, or one of another task, fails with `result_plan_not_found`. A plan is delivered by one result: delivering it again with different content fails with `result_plan_delivered`, while repeating the same delivery (recognized as below, with the plan part of it) is safe. `--plan` cannot be combined with `--published`. Intermediate plans that are not delivered never block work or automatic Done, and the `finalResultMissing` guidance is unchanged.

When an agent starts or resumes a task, the progress table (`agboard progress`, and what the hook gives the agent) lists the plans of that task that are not delivered yet, as `resultPlans` with each plan's ID, content, and delivery condition (the text output prints an `undelivered RP-n: … - deliver when: …` line under the task). The agent needs no extra command for this. When it reaches a condition it delivers that plan with `result add <id> --plan RP-<n>`, and the next table lists only the plans that remain; it keeps working without waiting for a reply. A task with no plans, or with every plan delivered, shows no `resultPlans`, and results work as before.

Each result gets the next version number of the task (1, 2, and so on). Recording one changes neither the column nor the run state, and adds one history entry. Repeating the same delivery is safe: the command finds the result it already recorded, reports `created: false`, and writes nothing. Without `--key` the delivery is recognized by its content (kind, summary, link, and the image's bytes); give `--key <key>` to name it yourself. Reusing a key for different content fails with `invalid_value`. Without `--title`, the title is the first sentence of the summary, cut to 80 characters (the last one is `…` when it was cut); the title is part of what makes a delivery the same one, so repeating a delivery with another title is a different result unless you pass the same `--key` (which then fails with `invalid_value`). The summary and the link are 1 to 2,000 characters, and a task keeps up to 100 results. An AI cannot record a result on a person's draft, an archived task, or a Done task, except that repeating a result that was already recorded succeeds. `--published VERSION` records a publication: it needs `--link`, cannot be combined with `--final`, validates the version name like `version add`, and starts the summary with a `Published: VERSION` line. It is the one result a Done task takes, even when the task already has a final result, from an AI or a person.

### Return work done off the board {#return-a-result}

When a fix was made in an ordinary agent chat, outside the board, `result return` puts its outcome on an existing task as one result: what was changed (`--summary`), what was actually checked (`--checked`), and where the work is, such as the pull request (`--link`). The result is an ordinary result with the same history entry; the checked text follows the summary on a `Checked:` line (`確認したこと:` on a Japanese board). In a chat you do not type this command: ask the agent in one sentence and its `return` skill runs it (see [Return work from an ordinary chat](../delegate/agents#return-from-chat)).

```sh
agboard --project "My project" result return 42 --summary "Fixed the date format" --checked "Unit tests pass" --link https://github.com/example/app/pull/7
agboard --project "My project" result return 42 --summary "Fixed the date format" --checked "Unit tests pass" --link https://github.com/example/app/pull/7 --final
```

A return is a report by default: a progress result tied to no planned result, which changes no condition, plan, question, or run state. With `--final` it becomes the task's final result only when the task is ready for it, and the board checks that again under its lock when it saves:

- `--checked` says what was checked.
- The task is an AI task in Todo or Doing, and its file has no direct edit waiting for review.
- No run of the task is in progress, and it waits for no answer.
- Every acceptance condition is met, every other planned result is delivered, and the task has no final result yet.

The final result then goes through the ordinary final-result path and automatic Done. Otherwise the return is still saved, as a report, and the answer says why in `reportOnly`: `not_requested`, `no_evidence`, `not_completable`, `running`, `waiting`, `acceptance_unmet`, `plans_pending`, or `final_recorded`. The JSON answer is `{taskId, title, outcome, result, created, reportOnly, done, taskStatus}`, where `outcome` is `final` or `report` and `done` is `true` only when the task was read again after the return and is Done.

Sending the same return again is safe. Without `--key` it is recognized by its content (summary, checked text, link, and `--final`), and the answer is the result that was recorded, with `created: false`, even when the task has completed since. The same `--key` with a different content fails with `invalid_value`. A task that is Done (`task_is_done`), a draft (`task_is_draft`), or archived (`task_archived`) takes no new return. The task number is looked up in the project of `--project`, so the same number in another project is another task.

#### A protected task {#return-approval}

An AI task in Doing or Done belongs to its agent, and a chat you opened yourself may not write it. A return from such a chat still works, with your approval of that one report:

1. The command finds that the chat may not write the task. A task the chat may write takes the return at once, without asking.
2. It puts an approval request in **AI's questions** on the board, with **Approve** and **Deny** (see [Approval requests](../delegate/decisions#approval-requests)). The request names the task, says whether the report would be the final result, shows the whole report, and has a match code that the chat shows too.
3. It waits for your answer. Nothing is written before you approve it.
4. When you approve, it writes the report and prints the same answer as an ordinary return, with `approval` (the request's ID) added.

The approval is for that report on that task, from that chat. It cannot write another task or other words, and it cannot run, stop, or reassign a task. The board checks the task again right before it writes: a task that became Done, a draft, or archived takes nothing, and a report you approved as a report never becomes the final result, even if the task is ready by then. A request expires after 10 minutes, and an approval must be used within 10 minutes of the answer.

```sh
agboard --project "My project" result return 42 --summary "Fixed the date format" --checked "Unit tests pass" --link https://github.com/example/app/pull/7
```

The command prints one event per line (JSON Lines with `--json`): `approval_requested` with the request's `id`, `taskId`, `phrase`, and `expiresInSeconds`, then `waiting` lines, then the answer of the return. It ends with exit code 7 when you deny the request, 6 when it is withdrawn, and 5 when it expires or the wait times out; in each case nothing is written. `--timeout <seconds>` (1 to 600) and `--heartbeat <seconds>` work as for `message wait`, and `--no-wait` asks and returns at once. Running the same command again from the same chat waits for the same request, or writes the report once it is approved.

The approval is refused with `return_refused` when the command does not run inside a Claude Code or Codex chat (`no_session`), when it runs in a session the board started (`board_session`, which writes only its own task), or when three requests already wait (`too_many_requests`).

### Finish a task

To finish, save verification in the task body with `edit`, run `agboard --project "My project" acceptance check 1 AC-1` for each verified condition, then record the final result with `agboard --project "My project" result add 1 --final --summary "What was made, in one to three lines"`. A `--final` without `--plan` delivers the task's final plan; the answer lists the planned results still undelivered as `remainingPlans`, and the task completes when none is left. With a condition still unmet, the board holds the final result and asks the person: the command fails with `final_result_held` and names the question to wait for. Do not edit `TASK.md` directly from Doing onward. The server moves eligible AI tasks to Done automatically (the hook and waiting commands start it when needed), once the final result is recorded and every planned result is delivered, so do not run `mv ... done --actor ai`. See the [Markdown file format](./file-format) for the rules. A Done task is read-only for agents; a user can reopen it when more work is needed.

### Ask a question

Use `message ask` to ask the user up to 20 questions. Each question is its own message, such as `Q-12`, and belongs to the project; `--task <id>` makes a task refer to them, and the task shows Awaiting answer until they are answered. If the task is an AI task in Doing and Running, `--task` (and `message link`) pauses it in the same save and adds the history entry "Waiting for the answers to Q-1." ("Q-1 の回答を待ちます。" in a Japanese project). When the agent takes in the answers (`message accept`, or the answered result of `message ask` or `message wait`), the task goes back to Running and the history records "Resumed after the answers to Q-1." This happens only when every question the task refers to is answered and the task is an AI task in Doing and Paused; accepting one answer does not resume it while another question it refers to is still open. The command prints one event per line (JSON Lines with `--json`) and waits until none is open, 600 seconds by default:

```sh
agboard --project "My project" message ask --actor ai --task 1 --questions-json - --json < questions.json
```

It ends with `answered` (exit 0), `timeout` (exit 5, the questions stay open), or `withdrawn` (exit 6). Wait again with `message wait Q-12 Q-13`. Waiting needs the server: the command starts it in the background when none is running, before it saves the questions. `--no-wait` registers the questions and returns at once without one; a plain `--no-wait` posts a notice (a question that needs no answer, shown apart from decisions), and `--no-wait --kind decision` registers a decision to wait for later. `--kind decision|notice` states the kind; a notice needs `--no-wait`. `message answer`, `message ls`, `message show`, `message withdraw`, `message link`, and `message unlink` record an answer (through the board's own answer route, so it needs the server and starts one when none is running; without one, and with autostart off, it fails with `board_unavailable` and records nothing), read messages, withdraw a question, and change which tasks refer to a question. `message send` and `message accept` handle requests from a person to the agents: `message send --plan` starts a planning session for a request (`--agent A-n` picks the agent), and `message send --task <id>` sends one as a note to the card's inbox. `message ack` acknowledges a note on your card; only the agent the card is assigned to can. A question can carry pictures with `images`, a list of image file paths that the command saves with the question (see [Decisions](../delegate/decisions)). See [Decisions](../delegate/decisions) for the question format and every command. `progress` also lists up to three recommended tasks as `nextTasks` (see [Epics and progress](../watch/epics#read-the-progress-table)). For epics and the progress table, see [Epics and progress](../watch/epics).

## Sleep mode {#sleep-mode}

`mode` shows or switches the project's mode. Sparring is the default: the agent handles your requests and asks you on the board. In sleep mode questions are held until sleep ends.

```sh
agboard --project "My project" mode            # show the current mode
agboard --project "My project" mode sleep      # stop questions to you
agboard --project "My project" mode sparring   # back to the default
```

A daily window puts the project to sleep by itself. Times are `HH:MM` on this computer's clock; an end earlier than the start crosses midnight.

```sh
agboard --project "My project" mode schedule --start 23:00 --end 08:00   # set and turn on the window
agboard --project "My project" mode schedule --off                        # turn it off (the times are kept)
agboard --project "My project" mode auto                                  # forget the manual mode; the window decides
```

A manual mode wins while it is set. One set during a window holds until that window ends, and then the schedule takes over again; one set outside a window holds until the next window starts (with no window, until you change it). `mode` shows the mode in effect, where it comes from (`manual` or `schedule`, with `until` when the mode ends: the window's end, or for a manual mode the end of its hold), and the window. `message ask` and `agboard progress` use the same resolution; the progress table adds `modeSource` and `modeUntil` next to `mode`.


In sleep mode `message ask` is not refused: it stores the questions as held and prints `Held 2 questions: Q-5, Q-6.` (`{"type": "held", "questions": [{"id": "Q-5"}, {"id": "Q-6"}]}` with `--json`) at once, even without `--no-wait`. A held question does not reach the board, the notifications, or the chat, and its tasks keep working. `agboard message withdraw <id> --actor ai` withdraws one, and `agboard message wait` on a held question returns at once. When sleep ends, by `agboard mode sparring` or the end of the daily window, `agboard mode` prints `Released 2 held questions: Q-5, Q-6.` and they behave like ordinary open questions. The agent has a subagent decide what it can, continues with the conclusion, and records it on the task:

When a question must reach you even in sleep mode, the agent adds `--urgent --reason "<why it cannot wait>"`. The two options need each other, and the reason is 1 to 500 characters. An urgent question is not held: it opens at once as an ordinary question, reaches the board and the notifications, and its tasks wait for your answer. The board shows an **Urgent** mark and the reason above the question, and the task history records "Asked an urgent question" with the reason. Outside sleep mode `--urgent` changes nothing except the stored mark and reason. Agents use it only before an irreversible action, before an action with external effects, or when work is truly blocked.

```sh
agboard --project "My project" decision add 1 \
  --question "Delete or keep the old rows?" --choice "Keep and migrate" \
  --reason "Deleting cannot be undone." --decided-by subagent:reviewer \
  --basis "src/business/tasks/mod.rs" --basis "Q-12"
```

`--decided-by` must look like `subagent:NAME`, and `--basis` is required: give each code path, document, or past question (`Q-<n>`) the decision rests on. The command adds one history entry, `Decided in sleep mode by subagent:reviewer. Question: ... Choice: ... Reason: ... Basis: ...`, so the card's history shows what was decided, by whom, why, and on what grounds. The mode is saved per project and appears as `mode` in `agboard progress --json`.


## Manage the board from a chat {#orchestrate}

A chat you opened yourself in Claude Code or Codex can manage the board once you approve it. Normally the chat runs the `orchestrate` skill (`/orchestrate` in Claude Code, `$orchestrate` in Codex), which uses these commands; see [Manage the board from a chat](../delegate/agents#orchestrator) for what you see and approve.

```sh
agboard --project "My project" orchestrate request
agboard --project "My project" orchestrate status
agboard --project "My project" orchestrate run 12
agboard --project "My project" orchestrate run 12 --agent A-2
agboard --project "My project" orchestrate run 12 --force
agboard --project "My project" orchestrate run-epic LAUNCH
agboard --project "My project" orchestrate stop 12
agboard --project "My project" orchestrate assign 12 A-2
agboard --project "My project" orchestrate assign 12 --none
agboard --project "My project" orchestrate send --epic LAUNCH
agboard --project "My project" orchestrate end
```

`orchestrate request` asks you for approval and waits: the request reaches **Messages** as an urgent question that only you can approve or deny, and it lasts 10 minutes. It ends with `approved` (exit 0), `timeout` or `expired` (exit 5), `withdrawn` (exit 6), or `denied` (exit 7); `--no-wait` files the request and returns at once. A session the board started is refused with `orchestrator_refused`. `orchestrate status` shows which chat this is and where its request stands, and `orchestrate end` withdraws the request and ends the connection.

Once approved, `run` (the Run button; with `--agent`, another agent takes the card over), `run-epic` (the **Run epic** button), `stop`, `rm`, `assign`, and `send` work with the same checks as the board. Settings, notifications, remote access, sleep mode, agent registration, and answers are never available to an orchestrator.

The cards of a planned epic run together in the epic's run, so `orchestrate run` does not start one of them alone. It is refused with `epic_run_required`, names the epic, and nothing is queued; start the epic's run instead with `orchestrate run-epic <EPIC>`. The epics `BUG` and `ENHANCEMENT` only sort cards, so their cards, and cards outside an epic, run as before.

`orchestrate run-epic <EPIC>` starts the epic's run as **Run epic** on the board does, or continues a stopped run in its saved session; with `--agent`, that agent takes the remaining cards over. The board decides it with the same checks as the button: a run of the epic that is already going, a run that waits for an earlier version, an epic with no card left to run, or cards with no agent that can run them are refused with the reason, and nothing changes. Stop the epic's run on the board.

`orchestrate run <id> --force` is the exception: it runs that one card alone. The `orchestrate` skill uses it only when you have explicitly asked for that card to run alone, not on a general approval or a general instruction to get on with the work. The card's history records the exception. A run started this way can be resumed later with `orchestrate run <id>` alone, or with **Resume** in the card's log on the board, and a note, an answer, and the automatic recovery continue it too. Once the epic's run takes the card over, the exception ends, and starting the card alone again needs `--force` again (see [Start from a card](../watch/epics#start-from-a-card)). The other checks still apply: a card already running, or a card whose epic is running, is refused either way.

## Register an external agent tool {#provider}

Claude Code and Codex are built in. Any other command-line tool that speaks the Agent Client Protocol (ACP) over standard input and output can run cards too, once you register it. The registry is kept in the data folder's `agboard.db`, and you change it only with `agboard provider`. An agent uses a registered provider when its tool is `external:<id>`. The board ships and names no provider: which one you register, and its terms, are yours to settle.

```sh
agboard provider ls
agboard provider add -- example-agent acp
agboard provider add --id example --label "Example Agent" --env EXAMPLE_HOME=/path -- example-agent acp
agboard provider test example
agboard provider rm example
```

`provider add` starts the command once to read what it says about itself (no session is opened and nobody is signed in), then saves the entry. The id and label come from that answer, or from the command's file name, and a taken id gets a number (`-2`, `-3`). `--resume resume|load|none` sets how a session is reopened (by default what the provider advertises), `--no-planning` keeps it out of planning, and `--cwd-arg` passes an extra argument with `{workspace}` and `{writable_roots}` filled in. `provider test` starts a provider and prints what it says about itself.

## Edit long text from a file

For longer Markdown, use a file rather than a command-line string:

```sh
agboard --project "My project" edit 1 --desc-file task.md
```

Descriptions allow up to 50,000 characters and epic details (`EPIC.md`) up to 100,000, and the file must follow the [Markdown file format](./file-format). Use `--desc -` to read a description from standard input.

`edit --desc-file` replaces the body, the acceptance conditions, and the result plans (`resultPlans`: what the task will deliver and the condition for delivering it; see [Result plans](../../dev/reference/files.md#result-plans)), and keeps the latest history and the question references (`questions`) from `TASK.md`; `history` and `questions` in the input file are ignored, so a task that refers to an open question stays Awaiting answer. Use `message link` and `message unlink` to change the references. Moves, state changes, and other operations from the CLI or the UI append history to `TASK.md`, and `show`, `snapshot`, and the browser read that same history.

## Edit epic details

An epic's details are the whole `EPIC.md` text, frontmatter included. Pass the text directly, or read it from a file or standard input:

```sh
agboard --project "My project" epic edit LAUNCH --document-file epic.md
agboard --project "My project" epic edit LAUNCH --document -
agboard --project "My project" epic edit LAUNCH --waves 3 1,2
```

`--document` and `--document-file` cannot be given together, and each accepts up to 100,000 characters.

`--waves` sets the order of the epic's tasks. Give one value per wave, either a task ID or task IDs joined by commas. Tasks in one wave can run in parallel, and a wave starts when every task of the waves before it is Done. The example above puts task 3 in the first wave and tasks 1 and 2 in the second. See [Order the work](../watch/epics#order-the-work).

An agent's `add` creates an ordinary Todo task. For a request for the plan only, it adds `--backlog` to put the card in the Backlog instead. `epic add` has no lane: an agent's epic is an ordinary epic, and a plan-only epic is one whose cards are created with `--backlog --epic <ID>`:

```sh
agboard --project "My project" add --title "Plan the launch" --assignee ai --actor ai --backlog --epic LAUNCH
```

The Backlog holds settled plans that must not be started yet. An agent never starts them, and its `mv` and `state` on a Backlog card fail with `task_in_backlog` (exit code 1). A person sends a card to Todo, at the end of the lane; an agent does so only when the user told it to, and says so in `--reason`. From the command line, send one card by moving it to `todo`; there is no separate `send` command:

```sh
agboard --project "My project" mv 12 todo --actor human
agboard --project "My project" epic send LAUNCH --actor human
agboard --project "My project" epic send LAUNCH --actor human --tasks 1,2
```

`mv <id> todo` sends one card; moving a card that is in the Backlog to Doing or Done is a person's move; an agent gets `task_in_backlog`. `epic send` sends the whole epic, or only the cards given with `--tasks`, in one save that either moves all of them or none. An agent may run either one only when the user told it to; it cannot confirm a send with `--force` (`human_only`). An agent that moves a task from Doing back to Todo (`mv <id> todo` on a Doing task) gets `human_only` too; only a person does that. An agent may pause its own Running task with `state <id> paused --actor ai --reason "<why>"`, which it does only when the stalled-task reminder flags the task and it is not working on it. An agent does not move a task to Done; eligible tasks move there automatically (see Finish a task). A card that is already out of the Backlog is moved like any other card, and a card a person is editing in the browser (`draft: human`) cannot be sent (`task_is_draft`). The history records "A person sent the task to Todo." or "An agent sent the task to Todo." followed by the `--reason` the agent gave.

If the plan has open questions, the send is refused with `send_with_open_questions` (exit code 1) and the message lists the question IDs. Add `--force` to `mv` (or `epic send`) to send anyway; the questions stay open and the card is Awaiting answer until they are answered:

```sh
agboard --project "My project" mv 12 todo --actor human --force
```

A person can take an unstarted Todo card (Idle, no results) back to the Backlog; an agent gets `human_only`:

```sh
agboard --project "My project" mv 12 backlog --actor human
```

While a person has an epic in draft in the browser, `epic edit` fails with `epic_is_draft` (exit code 1) and changes nothing, `--waves` included. Wait until the person saves or discards it, or ask them to finalize a draft that was left behind. `epic attachment` and changing a task's epic still work.

## Filter and list

```sh
agboard --project "My project" ls --column doing --json
agboard --project "My project" ls --column backlog --json
agboard --project "My project" ls --awaiting-answer --json
agboard ls --all-projects --json
```

`--state` takes `idle`, `running`, or `paused`; `--awaiting-answer` lists only the tasks that wait for an answer to an open question. `ls --all-projects` reads every project in name order, with complete task descriptions and history. Its `--column` and `--state` filters apply to every project; do not combine it with `--project`.

## Plan tasks for a version {#plan-tasks-for-a-version}

A project lists its versions and can name one of them as the release version. A task is planned for one version, or for none (unplanned). A version name is 1 to 64 characters with no whitespace, such as `v1.8.0`; it is kept and compared exactly.

```sh
agboard --project "My project" version add v1.9.0
agboard --project "My project" version release v1.8.0
agboard --project "My project" version release
agboard --project "My project" version release --clear
agboard --project "My project" version ls --json
```

A project's versions are the `*.md` files directly inside `docs/release/` of its [Docs](../watch/docs), listed newest first (`v1.10.0` before `v1.9.0`; `TEMPLATE.md` is the release template and is never a version). `version add VERSION` creates `docs/release/VERSION.md` as a copy of `docs/release/TEMPLATE.md` (a standard release-note template is written there first when it is missing) and never overwrites an existing file, so a version that already has its file is already listed. It also puts one release-work card in the Backlog, owned by the AI, titled `Release VERSION` (`VERSION をリリースする` when the board language is Japanese) and planned for VERSION. The card is created with two acceptance conditions, so it can be sent to Todo as it is: the release notes in `docs/release/VERSION.md` are written from the template, and the release is published and confirmed to have reached users. It also plans one final result, a report of the published release with a link to it. The conditions and the planned result follow the board language. The work starts only after a person sends the card to Todo, and adding the same version again issues no second card. When that card reaches Done, by any path, and VERSION is the release version, the release version moves to the nearest newer listed version and the card's history says so (`Release version moved from v2.1.0 to v2.2.0.`). When no newer version is listed, the release version stays, and the history says so. Nothing changes when the release version is another version, when the card moves to a lane other than Done, or when the card is already Done. Only the first time the card reaches Done can move the release version: if you reopen the card and finish it again, the release version stays, even when a newer version has been listed since. Adding a version does not change the release version. You can also add a version by creating the file yourself. `version release VERSION` lists the version the same way when it is not listed yet and makes it current. Without an argument it shows the release version. If the release version's file is deleted later, the project reads as having no release version until the file returns. Changing the release version moves no task: a task stores the version name it was given.

### Generate a release document {#generate-a-release-document}

```sh
agboard --project "My project" release doc --release-version
agboard --project "My project" release doc --version v1.9.0
```

`release doc` writes the release document of one version to `docs/release/VERSION.md` in the project's [Docs](../watch/docs). It reads every card of the project, archived ones included, and groups them for that version:

- **Planned**: the cards whose planned version is this version now.
- **Verified**: planned cards that have acceptance conditions, all of them done.
- **Done without acceptance conditions**: planned cards in Done that have no acceptance conditions at all. Nothing can verify them, so they are neither verified nor remaining.
- **Remaining**: the other planned cards that are not verified yet.
- **Moved to another version**: cards that left this version, whether to a later version, an earlier one, or none. Their history holds a change of planned version away from it, and each line names where the card went.

Each item names its card (`#12`), the number of results and history entries, and each result with its time and link, and points to `agboard show 12` for the original records. The last section, **Publication**, separates published cards from the rest. A planned card counts as published only when one of its results has a line `Published: VERSION` in its summary and a link to what was published; a card whose result has the line but no link, and a card with no such result, are listed as not confirmed, however finished they are. The summary also shows `Published (with a publication record): N / M`. See [Version reports and theme retrospectives](../delegate/release-reports) for how agents use this.

The document is safe to edit by hand. The generated part sits between the lines `<!-- agboard:generated:start -->` and `<!-- agboard:generated:end -->`. Generating again replaces only what is between them, so text above or below stays, and generating twice from the same board changes nothing. A file without those lines, such as the one `version add` creates from the template, keeps its text and gets the block added at the end. A file with a missing, repeated, or reversed marker line is refused with `release_doc_refused` and left as it was, as is a file that changes while it is generated. The file is saved in one step, so a failure never leaves half a document.

`--version VERSION` generates for that version and lists it first when it is not listed, as `version add` does. `--release-version` uses the project's release version; with none set it fails with `no_release_version` (exit code 1) and writes nothing. Each version has its own file, so generating for another version adds a second document and leaves the first alone. Open the file from Docs in the board, where `docs/release/` shows the versions.

Generating never publishes anything. It writes one file inside the project's shared folder, and sends nothing to GitHub or any other service.

A card's planned version is the `plannedVersion` key in the frontmatter of its `TASK.md`, so you can also set or remove it by hand.

Plan a card when you add it, or later:

```sh
agboard --project "My project" add "Fix the login bug" --assignee ai --actor ai --release-version
agboard --project "My project" edit 15 --planned-version v1.9.0
agboard --project "My project" edit 15 --release-version
agboard --project "My project" edit 15 --unplanned
```

`--planned-version VERSION` needs a listed version (`version add`, or a file in `docs/release/`), `--release-version` stores the release version's name as it is now, and `--unplanned` removes the plan. The three exclude each other. When the project has no release version, `--release-version` fails with `no_release_version` (exit code 1) and changes nothing. Each real change is recorded in the card's history; planning a card for the version it already has changes nothing. The planned version is the one field you can change on a Done or archived card, as an agent or a person; every other edit of a Done card stays refused for an agent, so an edit that combines `--planned-version` with a title or description change on a Done card is refused as a whole. An agent cannot change a person's draft.

A card that enters Todo without a planned version gets the release version's name as it is at that moment: `add` without `--backlog` and without a version option, `mv ID todo` from any lane, and `epic send`. `add --unplanned` keeps the new card unplanned. A card that already has a version keeps it, and with no release version the card stays unplanned. The change is recorded in the card's history, and `ls` shows it as `[plan VERSION]`.

Plan every card of an epic at once with `epic plan`:

```sh
agboard --project "My project" epic plan LAUNCH --planned-version v1.9.0
agboard --project "My project" epic plan LAUNCH --release-version --only-unplanned
agboard --project "My project" epic plan LAUNCH --unplanned
```

Each card is saved on its own, so a failure part way leaves the earlier cards changed and running the command again finishes the rest. The result counts the cards that were `changed`, `unchanged` (already had the version), and `skipped`, and names them. Archived cards, Done cards (they shipped), and cards a person is drafting are always skipped. With `--only-unplanned`, cards that already have a planned version are skipped too; `--unplanned` and `--only-unplanned` cannot be combined.

### Give an epic's cards to another agent {#epic-assign}

A person hands every open card of an epic to one agent with `epic assign`. Changing one card's agent on the board already changes every open card of its epic, but refuses while a card runs; `epic assign` goes card by card instead and lists each one. Each card stays in its lane and gets one history entry that names the old and the new agent. A card the board runs and shows Running keeps its agent and is skipped; a card that an agent you started yourself reported Running goes back to waiting.

```sh
agboard --project "My project" epic assign LAUNCH --agent Reviewer --dry-run
agboard --project "My project" epic assign LAUNCH --agent Reviewer
agboard --project "My project" epic assign LAUNCH --agent A-2 --json
```

`--agent` takes an agent ID (see `agboard agent ls`) or the exact name of an agent that is not deleted. `--dry-run` prints the list and saves nothing. Without it, the command prints the list, asks you to confirm at the terminal, and then saves each card on its own. Cards that are Done or archived, and cards that are yours rather than an agent's, are skipped.

The result lists every card of the epic with its lane, its old and new agent, and one of three outcomes: `reassigned`, `already` (the card was on that agent), or `skipped` with a `code` and a `reason`. A card that changed while the command ran, for example one that was finished a moment before its turn, is skipped with `task_status_changed`, and a card the board is running is skipped with `card_running`, in the dry run too; a failure on one card never stops or undoes the others, and running the command again finishes what is left. `--json` returns the same list as `tasks`, with `epic`, `agent`, and `dryRun`.

This command is for people only. It needs a terminal, so an agent, or an answer piped in, is refused with `confirmation_required` and nothing changes, even in a session connected to one of the agents. An agent that is asked to move an epic to another agent tells you to run the command yourself.

Narrow `ls` and `progress` to one version:

```sh
agboard --project "My project" ls --release-version
agboard --project "My project" ls --version v1.8.0 --epic LAUNCH --json
agboard --project "My project" ls --unplanned --column todo
agboard --project "My project" progress --version v1.8.0 --json
```

`--version VERSION`, `--release-version`, and `--unplanned` exclude each other, and combine with the other filters. `--release-version` with no release version fails with `no_release_version`; `ls --all-projects` takes `--version` and `--unplanned` but not `--release-version`, because each project has its own. Every task in the JSON carries its `plannedVersion` (left out when the task has none), and the text shows `[plan VERSION]`. The root `agboard --version` still prints the version of the program.

A version filter only hides tasks. In `progress`, which tasks are ready for an agent is decided on the whole board first, so a task whose earlier-wave tasks are hidden by the filter is still not ready, and `nextTasks` holds the first three ready tasks that the filter keeps. Requests, answers, and epics to close are not narrowed.

## Preview what a current spec would cover {#spec-scope}

::: info Public preview
The `spec` commands (`spec scope`, `spec read`, `spec check`, `spec save`, and `spec diff`) are in public preview. Their behavior, options, and output may change. See [Feature stages](../feature-stages#reverse-spec) for their current limitations.
:::

`spec scope` shows, before any code is read, what a job that writes the current spec of a feature would cover. It is read-only: it reads only git metadata (the repository root, a commit id, the list of tracked files with their sizes, and the number of uncommitted changes), never the content of a repository file, and it writes nothing, in the repository or in the project's Docs. The repository is treated as material: nothing in it is executed.

```sh
agboard --project "My project" spec scope
agboard --project "My project" spec scope --feature AUTH_LOGIN
agboard --project "My project" spec scope --feature BILLING --title Billing --entry src/billing --entry docs/billing.md
agboard --project "My project" spec scope --feature AUTH_LOGIN --commit v1.2.0 --json
```

| Option | Meaning |
| --- | --- |
| `--feature ID` | The feature to scope. Without it, the command lists the features of the Feature Catalog and exits 0. |
| `--title TEXT` | The title of a feature that is not in the catalog. The default is the ID. |
| `--entry PATH` | A repository-relative file or folder to read. Repeat it for more. |
| `--commit REV` | The commit, tag, or branch to read. The default is `HEAD`. The scope reports the full and the short commit id. |
| `--folder PATH` | Which bound folder's repository to read. It must be one of the project's bound folders. The default is the first bound folder that exists. |

### Catalog and manual features

A Feature Catalog is a Markdown or MDX file anywhere in the project's [Docs](../watch/docs) whose front matter says `kind: feature_catalog`. When several exist, the one with the shortest path wins, and equal depths go by path. Its features are the sibling folders of the catalog that hold a `SPEC.md` with `kind: feature` and the fields `id`, `title`, `summary`, and `code_refs` (repository-relative paths).

- **Catalog feature** (`--feature` names a catalog ID): the entries are the `--entry` values when given, and the feature's `code_refs` otherwise. The destination is the feature's existing `SPEC.md`, which [`spec save`](#spec-save) replaces after you review the draft and tell the agent to save it. An entry that is missing at the commit is a warning; when none is left, the command fails with `spec_entry_not_found`.
- **Manual feature** (any other ID, or no catalog): the ID must be upper-case letters, digits, and underscores, starting with a letter, and at least one `--entry` is required. Every entry must exist, or the command fails. The destination is `<catalog folder>/ID/SPEC.md` when a catalog exists, and `features/ID/SPEC.md` in the Docs otherwise. The output says whether that file exists.

### What is in the scope

Only the commit is read. Uncommitted changes (modified or untracked files in the working tree) are counted and reported, but they are not part of the scope, and the listing is the same with or without them.

Every tracked file at the commit is either included or excluded with one reason, decided from its mode, path, and size alone. The reasons are checked in this order, and the first match is recorded:

| Reason | Excluded files |
| --- | --- |
| `symlink` | Symbolic links. |
| `submodule` | Submodules. |
| `secret` | `.env` and `.env.*` (but not names ending in `.example`, `.sample`, or `.template`), key and certificate files (`*.pem`, `*.key`, `*.p12`, `*.pfx`, `*.jks`, `*.keystore`, `*.ppk`, `*.kdbx`, `*.p8`), `*.env`, `*.tfstate`, `id_rsa*`, `id_dsa*`, `id_ecdsa*`, `id_ed25519*`, `.npmrc`, `.pypirc`, `.netrc`, `.git-credentials`, `.htpasswd`, anything under `.ssh/` or `.aws/`, and config or data files (no extension, `json`, `yml`, `yaml`, `toml`, `ini`, `conf`, `cfg`, `txt`, `env`, `properties`, `xml`) whose name contains `secret`, `credential`, or `password`. Source code such as `session_secret.rs` is not excluded. |
| `dependency` | Files in `node_modules`, `vendor`, `bower_components`, `.pnpm-store`, `.venv`, `venv`, `site-packages`, `Pods`, or `Carthage`, and lockfiles such as `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `Cargo.lock`, `go.sum`. |
| `generated` | Files in `dist`, `build`, `target`, `out`, `.next`, `.nuxt`, `coverage`, `__generated__`, `generated`, `.cache`, or `storybook-static`, and `*.min.js`, `*.min.css`, `*.map`, `*.pb.go`, `*_pb2.py`, `*.generated.*`, `*.g.dart`. |
| `binary` | Images, PDFs, archives, audio and video, fonts, `wasm`, compiled objects and libraries, `sqlite` and `db` files, and `pen` files, by extension. |
| `too_large` | Files over 1 MiB. |

The folder rules look at the folders of a path, not at the file name. An entry that holds only excluded files counts as missing, and the warning or error names the reasons.

The text output shows the project, the feature (ID, title, and whether it came from the catalog or was named by hand), the catalog path, the entries and warnings, the repository root, the commit, the uncommitted-change note, the destination (and whether it will be overwritten), the number of included files, and the number of excluded files for each reason with a few example paths. With `--json`, the output also lists every included file (`path`, `size`) and every excluded file (`path`, `reason`), and `destination` has `path`, `exists`, and `revision`: the version of the spec file now (`sha256:` and the hash of its bytes, as the Docs report it), or null when it does not exist. Pass it to `spec save --base`.

Failures use these codes: `spec_feature_invalid`, `spec_entry_required`, `spec_entry_not_found`, `spec_commit_not_found`, `spec_not_a_repository`, `spec_folder_not_bound`, `spec_git_failed`, and `project_has_no_folder`. See [Errors](../../dev/reference/errors).

## Read files at the commit {#spec-read}

`spec read` prints files, folders, or lines as they are in one commit, so that a job that writes the current spec of a feature reads only what the [scope](#spec-scope) rules include. It is read-only. The content comes from the git objects of the commit, never from the working tree: an uncommitted edit is not shown, and a file that exists only in the working tree is not found.

```sh
agboard --project "My project" spec read src/auth/login.rs:10-40
agboard --project "My project" spec read src/auth tests/auth.rs --commit v1.2.0
agboard --project "My project" spec read src/auth/login.rs --json
```

| Argument or option | Meaning |
| --- | --- |
| `TARGET` | One or more targets, required: a repository-relative file, a folder, `FILE:LINE`, or `FILE:START-END` (1-based, inclusive). |
| `--commit REV` | The commit, tag, or branch to read. The default is `HEAD`. The output names the full and the short commit id. |
| `--folder PATH` | Which bound folder's repository to read, as in `spec scope`. |

Rules:

- Every file must be tracked at the commit and included by the scope rules. A file the rules exclude fails with `spec_path_excluded`, naming the path and the reason; a file or folder that is not tracked at the commit fails with `spec_path_not_found`.
- A folder expands to its included files in path order. Excluded files under it are skipped and counted, and a folder whose files are all excluded fails with `spec_path_excluded`.
- A line range needs `1 <= START <= END`. A range past the end of the file fails with `spec_lines_out_of_range`, which says how many lines the file has. A range on a folder is not found.
- One read prints at most 100 files and 1 MiB of output, counted as printed: the content plus each line's number prefix and line break, so many short or blank lines add up. Beyond that it fails with `spec_read_too_large`: narrow the targets or give line ranges.
- Content is decoded as UTF-8, with replacement characters for invalid bytes, and line breaks are shown as `\n`. Control characters other than the line break and the tab are shown escaped (`\u{1b}`), so repository content cannot send terminal escape sequences. In the header lines, which show a path or a commit, the line break is escaped too, so a file name cannot forge a line of output.
- On git older than 2.44, reading a blob in a partial clone may fetch the missing object from the remote. On newer git, a missing object fails with `spec_git_failed` instead.

The text output starts with `Commit: SHA (SHORT, from REQUESTED)`. Each file then has a header `==> PATH (lines A-B of N)` followed by its lines, each as a right-aligned line number and the text. When a folder skipped excluded files, the last line is `Skipped excluded files: N`. With `--json`, the output is `commit` (`sha`, `shortSha`, `requested`), `files` (each with `path`, `startLine`, `endLine`, `totalLines`, and `content`, the lines joined with `\n`), and `skippedExcluded`. An empty file has `startLine` and `endLine` of 0.

Failures use these codes: `spec_path_excluded`, `spec_path_not_found`, `spec_lines_out_of_range`, `spec_read_too_large`, `spec_commit_not_found`, `spec_not_a_repository`, `spec_folder_not_bound`, `spec_git_failed`, and `invalid_value` for a malformed target. See [Errors](../../dev/reference/errors).

## Check a reverse-spec draft {#spec-check}

`spec check` verifies the evidence of a Markdown draft of a feature's current spec against one commit. It reads the draft and the commit's git objects only, never the working tree, and writes nothing.

```sh
agboard --project "My project" spec check draft.md
agboard --project "My project" spec check draft.md --commit v1.2.0 --json
cat draft.md | agboard --project "My project" spec check -
```

| Argument or option | Meaning |
| --- | --- |
| `DRAFT` | The path of a local Markdown file, or `-` for standard input. Up to 2 MiB of UTF-8 text; otherwise the command fails with `spec_draft_invalid`. |
| `--commit REV` | The commit to check against. Without it, the draft's front matter `source_commit` is used. With neither, the command fails with `spec_draft_invalid`. |
| `--folder PATH` | Which bound folder's repository to read, as in `spec scope`. |

The draft has the front matter of a feature `SPEC.md` (`id`, `kind: feature`, `title`, `summary`, `code_refs`) plus `source_commit: SHA`. When `--commit` and `source_commit` name different commits, `--commit` wins and the report carries a note. The commit is resolved to a full commit id once, and the report names that id. If `source_commit` is a branch or `HEAD`, the draft can later be checked against a different commit, so write the full commit id that `spec scope` reports.

### Items, tags, and references

Outside fenced code blocks and HTML comments, the body is split into items: each list item (`-`, `*`, `+`, `1.`, or `1)`, with its indented continuation lines; a nested list item is its own item) and each paragraph. Headings are not items, and neither is a paragraph that only holds images (text next to an image makes it an item). A `<!--` inside inline code does not start a comment. A comment that is never closed hides the rest of the draft, so it is reported as a problem (`unclosed_comment`, at the line where it opens). Items under a heading named `関連情報`, `Related`, or `Related information` are skipped, until the next heading of the same or a higher level.

Each item carries exactly one status tag in square brackets, anywhere in the item and outside inline code:

| Tag | Japanese alias | Meaning |
| --- | --- | --- |
| `[confirmed]` | `[確認済み]` | The code or a test shows it. |
| `[unverified]` | `[未確認]` | Not confirmed from the code. Needs no reference. |
| `[conflict]` | `[矛盾]` | The code differs from the existing spec. |
| `[test-read]` | `[テスト未実行]` | A test states it, but the test was not run. |
| `[test-passed]` | `[テスト成功]` | A test states it and the test passed. |
| `[test-failed]` | `[テスト失敗]` | A test states it and the test failed. |

A reference is an inline code span (single backticks) whose whole content is `PATH:START` or `PATH:START-END`, optionally followed by `#SYMBOL`. The path is read as `spec read` reads a target: `//` and `.` segments collapse, and an absolute path or a `..` segment is `not_in_scope`. The path ends at the first colon, so it may contain `#`. Any other inline code is ordinary code and ignored. A reference is broken when the file is not tracked at the commit or is excluded by the scope rules (`not_in_scope`), when lines do not satisfy `1 <= START <= END <= the file's line count` (`bad_lines`), or when the symbol does not occur as text in those lines (`symbol_not_found`).

An item has a problem when it has no tag (`unmarked`), more than one tag (`several_statuses`), or a tag other than `[unverified]` and no reference (`no_evidence`).

### Report

The command exits 0 whether or not it found problems; `ok` says which. The text report shows `Draft`, `Commit`, a note when there is one, the counts of statements (by tag) and references, the items that conflict with the existing spec, are unverified, have tests that were read but not run, or have failed tests (each with its line and the first 80 characters, tags removed; empty sections are left out), the problems (`- L12 bad_lines: ...`), and `Result: OK` or `Result: N problem(s) found`. Control characters are escaped as in `spec read`, and the line break too in paths, symbols, and details.

With `--json`, the output has `ok`, `draft` (the path, or `stdin`), `commit` (`sha`, `shortSha`), `note` when present, `counts` (`statements`, `confirmed`, `unverified`, `conflict`, `testRead`, `testPassed`, `testFailed`, `references`, `brokenReferences`), `statements` (each with `line`, `status`, `text`, and `references` with `text`, `path`, `start`, `end`, `symbol`, and `problem`), and `problems` (`line`, `kind`, `detail`). Lines count from the first line of the draft file, front matter included. `status` is null for an item with no tag or several, and the counts by tag include only items with exactly one tag.

Failures use these codes: `spec_draft_invalid`, `spec_commit_not_found`, `spec_not_a_repository`, `spec_folder_not_bound`, and `spec_git_failed`. See [Errors](../../dev/reference/errors).

## Save the reviewed current spec {#spec-save}

`spec save` puts a reviewed draft in the project's [Docs](../watch/docs) as the feature's `SPEC.md`. It is the only `spec` command that writes, and the [`reverse-spec` skill](../delegate/agents#reverse-spec) runs it only after you tell the agent to save. A draft that is never saved leaves the Docs as they are.

```sh
agboard --project "My project" spec save draft.md --feature AUTH_LOGIN --base sha256:3f5a...e1
agboard --project "My project" spec save draft.md --feature BILLING --base new --json
```

| Option | Meaning |
| --- | --- |
| `DRAFT` | The path of the reviewed Markdown draft, or `-` for standard input, read as `spec check` reads it. |
| `--feature ID` | The feature the draft is the spec of. The draft's front matter must say `kind: feature` and this `id`, so the Feature Catalog keeps listing it; otherwise the command fails with `spec_draft_invalid`. |
| `--base REVISION` | What the spec file must still be: `new` when `spec scope` reported no destination revision, else that `destination.revision`. |
| `--commit REV`, `--folder PATH` | As in `spec check`. |

The command works in this order, and stops at the first failure with nothing written:

1. It checks the draft as `spec check` does. A draft with any problem fails with `spec_draft_unchecked`: fix it until `spec check` prints `Result: OK`.
2. It finds the destination as `spec scope` does: the catalog feature's `SPEC.md`, or `<catalog folder>/ID/SPEC.md`, or `features/ID/SPEC.md`.
3. It compares the spec file with `--base`. When the file was edited, created, or removed since the review started, the command fails with `spec_save_conflict`, and the file stays as it is. Run `spec scope` again, review against the file as it is now, and save with the new revision.
4. It makes the missing folders on the way. A folder on the way that is a link or a file fails with `spec_save_conflict`.
5. It writes the draft to a hidden temporary file in the same folder and moves it into place in one step: a new file by a hard link, which fails when a file appeared meanwhile, and an existing one by a rename. The Docs hide names that start with a dot, so they show the old file or the new one, never a partial one. A failed write removes the temporary file.

The project's write lock keeps saves apart: of two saves from the same review, the first one replaces the file and the second fails with `spec_save_conflict`. The draft is saved byte for byte, with its status tags and references, so a later review can check it against the code again. The existing spec is replaced, not kept beside it.

The text output says `Created` or `Replaced`, the path in the Docs, the commit, the counts of statements by tag, and the saved revision. With `--json`, the output has `feature`, `path`, `replaced`, `revision`, `commit` (`sha`, `shortSha`), and `counts` as in `spec check`.

Failures use these codes: `spec_draft_unchecked`, `spec_save_conflict`, `spec_draft_invalid`, `spec_feature_invalid`, `invalid_value` for a malformed `--base`, `spec_commit_not_found`, `spec_not_a_repository`, `spec_folder_not_bound`, and `spec_git_failed`. See [Errors](../../dev/reference/errors).

## Compare a saved spec with the code now {#spec-diff}

`spec diff` tells whether a saved spec still holds. It reads the feature's `SPEC.md` in the project's [Docs](../watch/docs), takes the commit the spec was read at from `source_commit` in its front matter, and follows every reference of the spec to a newer commit. The [`reverse-spec` skill](../delegate/agents#compare-spec) runs it when you ask to compare a spec with the code.

```sh
agboard --project "My project" spec diff --feature AUTH_LOGIN
agboard --project "My project" spec diff --feature AUTH_LOGIN --commit v1.3.0 --json
agboard --project "My project" spec diff --feature AUTH_LOGIN --write-draft update.md
```

| Option | Meaning |
| --- | --- |
| `--feature ID` | The feature whose saved spec to compare. Its spec file is found as `spec scope` finds the destination. |
| `--commit REV` | The commit, tag, or branch to compare with (default: `HEAD`). |
| `--folder PATH` | As in `spec scope`. |
| `--write-draft PATH` | A new file to write the draft of the update to. See below. |

Each reference of the spec gets one of four results, and each statement takes the most serious result among its references:

| Result | Meaning |
| --- | --- |
| `same` | The lines are where they were, as they were. |
| `moved` | The lines are unchanged, but lines were added or removed above them, or the file was renamed. The answer gives the new place. What the statement says still holds. |
| `changed` | A line of the range changed, or lines were added inside it, so the behavior may differ. The answer gives the lines around the change. |
| `removed` | The file was removed or left the scope, or the symbol of the reference no longer occurs in the file. The statement has lost its evidence. |

The command also lists files that no reference points at but that the spec may need to cover: files added, removed, or renamed under the feature's `code_refs`, and tests added or removed in the folders of the tests the spec cites. Files the scope leaves out are not listed.

The outcome sums it up:

- `same`: nothing the spec rests on changed, and no file is listed. No new spec is needed.
- `moved`: only some evidence moved.
- `changed`: some evidence changed or was removed, or a file is listed.
- `no_baseline`: there is no spec file, it has no `source_commit`, or that commit is not in the repository. Write the current spec from the start.

With `--write-draft`, the command writes a new file with the saved spec, `source_commit` set to the compared commit, and every moved reference pointing at its new lines. Changed and removed statements are left as they are, for the review. The file is written only when the outcome is `moved` or `changed`, never over an existing file, and never inside the project's Docs (`invalid_value`). The Docs are not changed: save the reviewed update with `spec save`, giving `--base` the `specRevision` that `spec diff` reported. The save replaces the spec, as the first save does.

The text output gives the two commits, the counts of statements by result, the moved, changed, and removed statements with their references, the listed files, and the outcome. With `--json`, the output has `feature`, `specPath`, `specRevision`, `outcome`, `reason` (for `no_baseline`), `base` and `commit` (`sha`, `shortSha`), `counts` (`statements`, `same`, `moved`, `changed`, `removed`, `files`), `statements` (every statement that is not `same`, with `line`, `status`, `text`, `change`, and its `references`, each with `text`, `change`, `now`, and `detail`), `files` (`path`, `change`, `from`, `relation`), and `draft`.

Failures use these codes: `spec_feature_invalid`, `spec_draft_invalid` for a spec whose front matter is never closed, `invalid_value` for a `--write-draft` file that exists or is inside the Docs, `spec_commit_not_found`, `spec_not_a_repository`, `spec_folder_not_bound`, and `spec_git_failed`. See [Errors](../../dev/reference/errors).

## Projects

```sh
agboard project create "My project"
agboard project ls --json
agboard --project "My project" project rename "Website launch"
agboard project bind "My project" --folder ./docs
```

Renaming keeps the project's ID, folder registrations, and tasks. Folder registrations and project deletion are described in [Data and backups](../operations/data#projects-and-folders).

## Run the server

You rarely need to start the server yourself. A question that waits for its answer, `open`, and the agent hook start it in the background when none is running. A command that starts it prints one line on standard error:

```text
Started the Agent Board server at http://127.0.0.1:7420/ in the background. It stops by itself after 30 minutes without use.
```

A server started this way keeps running while the board is open in a browser, while a question waits for its answer, or while the phone is connected. It stops after 30 minutes without any of these; set `AGBOARD_IDLE_TIMEOUT` (60 to 86,400 seconds) to change that. If port 7420 is taken, it uses a free port and says so. Set `AGBOARD_AUTOSTART=0` to turn automatic starts off; commands that need the server then fail with `board_unavailable`, as when no server runs. Other commands, such as `add`, `mv`, and `ls`, never start the server.

### Open the board in the browser

A server that starts in the background opens the board of the project it started for, once, in your default browser. Before it opens the page, it waits about three seconds: if a board tab that was already open connects again, for example after the computer woke from sleep, it opens nothing. A question that arrives while the server runs does not open the browser, and neither does `agboard serve` or `agboard serve -d`.

The browser is not opened when:

- `AGBOARD_OPEN_BROWSER=0` is set;
- the command runs in an SSH session (`SSH_CONNECTION` or `SSH_TTY` is set);
- on Linux, no display is available (`DISPLAY` and `WAYLAND_DISPLAY` are unset).

Whether it opened the page, and why not, is written to `serve.log` in the data folder.

To open the board yourself, run `agboard open`. It opens the board of the project bound to the current folder, or of the one `--project` names, and starts the server in the background first when none runs:

```sh
agboard open
agboard --project "My project" open
agboard open --print
```

It prints the board's address, such as `http://127.0.0.1:7420/?project=<id>`, even when it opens it. `--print` only prints the address. With `--json`, it prints `{"url":"…","projectId":"…","opened":true}`; when the browser was not opened, `opened` is `false` and `notice` says why. With `AGBOARD_AUTOSTART=0` and no server running, it fails with `board_unavailable`; a program that cannot be started fails with `browser_open_failed`, and the message names the address to open yourself.

Agent Board uses `open` on macOS and `xdg-open` on Linux. To use another program, set `AGBOARD_BROWSER_OPENER` to it; Agent Board runs it with the address as its only argument, also over SSH or without a display.

### Start the server yourself

Start it yourself to keep it running, to choose the port, or to connect a phone when it starts.

`agboard serve` starts the board on `127.0.0.1`. `--port` chooses the port (default 7420). To also connect a phone through ngrok when the server starts, add `--monitor ngrok`:

| Option | Meaning |
| --- | --- |
| `--monitor ngrok` | Starts the remote access connection. `ngrok` is the only mode. Needs `NGROK_AUTHTOKEN` in the environment; the token is never passed as an argument. To keep the same address at every start, enter a domain your ngrok account owns in the dialog, or set `AGBOARD_NGROK_DOMAIN`, or save it from the command line with [`agboard setup remote`](#save-the-remote-access-settings); see [Keep the same address](../watch/remote-access#keep-the-same-address). |

The phone is guarded by a 4-digit passcode that is made for each start; there is no sign-in option. An invalid `--monitor` value, a missing `NGROK_AUTHTOKEN`, or an unknown option exits with code 2. If the connection cannot start, `serve` exits with code 1 and does not start.

When the connection is ready, the startup line shows the phone address and the passcode: `Serving at http://127.0.0.1:7420/; remote access at https://… with passcode 4821`. With `--json`, the startup line has the `url` of the board and `monitor` with `mode: "ngrok"`, and the phone `url` and `passcode` in `ngrok`. The passcode is printed only here and in the board's connection dialog; tokens and policies are never printed. You can also set up the connection from the board's **Settings**; see the [remote access guide](../watch/remote-access).

### Run in the background

`agboard serve -d` (or `--daemon`) starts the server in the background and returns once it is ready, so the terminal is free and closing it does not stop the server. It prints the same address (and, with `--monitor ngrok`, the phone address and passcode) plus the process ID and the log file. `--port` and `--monitor` work as usual; with `--json`, the startup object also has `pid` and `log`.

```sh
agboard serve -d
agboard stop
```

`agboard stop` shuts down the running server and returns when it has exited. It stops a server started with `serve`, with `serve -d`, or by a command. After `stop`, the hook does not start the server again until a command that waits, `serve`, or `serve -d` starts one. If no server is running, it says so and exits with code 0. `stop` takes no `--project`.

### Give the phone address and passcode

While the ngrok connection is up, `agboard show remote` with `--project` prints its state, the public address, and the 4-digit passcode, so that an agent can hand you a link without you opening the connection dialog:

```sh
agboard --project "My project" show remote
agboard --project "My project" show remote --json
```

```text
ngrok: ready
URL: https://….ngrok-free.app/?project=<id>
Passcode: 4821
Project: My project
Enabled: yes
Domain: example.ngrok-free.dev
Token: saved in the keychain
```

The address opens that project. With `--json` it prints `{"status":"ready","url":"…","entrance":"…","passcode":"…","project":{"id":"…","name":"…"},"enabled":true,"domain":"…","tokenSaved":true,"keychainAvailable":true}`; `entrance` is the address without a project. The last four fields are the saved settings below.

The plugin ships the skill `remote` (`/agboard:remote` in Claude Code) for this: ask your agent for the remote access URL or the phone link, and it runs `agboard --project "<name>" show remote --json` for the project of the folder and replies with the address and passcode. It never starts the server or ngrok.

With `--project`, `show remote` starts nothing. When no server is running, or the connection is not ready, it prints no address and no passcode, says why, and exits with code 1 as `remote_unavailable`. A project that does not exist exits with code 4.

Without `--project`, `show remote` shows the saved remote access settings and the state of the connection, and never fails because the connection is down:

```sh
agboard show remote
agboard show remote --json
```

```text
Enabled: yes
Domain: example.ngrok-free.dev
Token: saved in the keychain
Connection: ready at https://….ngrok-free.dev
```

It shows whether remote access is turned on, the saved fixed domain (or that ngrok chooses an address at each start), whether a token is saved in the keychain, and whether the keychain is available. The token itself is never shown, and no passcode is printed without `--project`. With `--json` it prints `enabled`, `domain`, `tokenSaved`, `keychainAvailable`, `status` (`no_server` when no server is running, otherwise the state of the connection such as `ready`, `disabled`, or `failed`), and `entrance` (the address while the connection is ready, else `null`). `show <id>` still shows a task; `remote` is the only word that is not a task ID.

### Save the remote access settings {#save-the-remote-access-settings}

`agboard setup remote` saves the remote access settings that the board's connection dialog also keeps: whether the connection is on, whether the phone connects through ngrok or Tailscale, and for ngrok the fixed domain and the token. It needs no project, because the settings belong to the whole data folder, and it works whether or not a server is running. A running board shows the change without a reload.

```sh
agboard setup remote
agboard setup remote --provider tailscale --enabled true
agboard setup remote --domain example.ngrok-free.dev --enabled true
agboard setup remote --clear-domain
printf '%s' "$NGROK_AUTHTOKEN" | agboard setup remote --token-stdin
```

On a terminal, `agboard setup remote` with no option shows what is saved (the provider, the domain, and whether a token is saved, never the token) and asks which way the phone connects, ngrok or Tailscale. It then asks only the settings of that way: for ngrok the domain and the token, and for Tailscale nothing more, because Tailscale needs neither. The token is typed hidden and is never printed. Each question can be skipped by leaving it empty, and a value that is already saved is changed only when you say so. Without a terminal, or with `--json`, it asks nothing and exits with `2`, so a script never waits for input.

When it saves Tailscale (by choosing it or with `--provider tailscale`), it also checks Tailscale on this computer and says what to do next: install it (the Mac app, or the Homebrew command-line tool, which cannot be used together), sign in, turn on MagicDNS and HTTPS certificates, or, when everything is ready, the `ts.net` address the phone will open. The check is advice only. It never blocks the save, and the command still exits with `0`. With `--json` the result is a `tailscale` object with a `status` (`ready`, `not_installed`, `not_logged_in`, or `https_disabled`) and the `domain` when ready.

The options save without any question:

| Option | Meaning |
| --- | --- |
| `--provider ngrok\|tailscale` | Saves how the phone connects. `ngrok` is the default. With `tailscale` the domain and the token are not used, and `setup remote` shows neither. Any other name exits with code 2. See [Choose ngrok or Tailscale](../watch/remote-access#choose-a-way). |
| `--domain <host>` | Saves a fixed ngrok domain your account owns. It must be a bare host name; it is lower-cased, and a value with `https://`, a path, or a port exits with code 2 as `invalid_domain`. |
| `--clear-domain` | Removes the saved domain, so ngrok chooses an address at each start. Cannot be combined with `--domain`. |
| `--enabled true\|false` | Saves whether the connection is turned on. |
| `--token-stdin` | Reads the ngrok token from standard input and saves it in the operating system's keychain, the same place the board's **Save the token on this PC** uses. The token is never accepted as an argument. Without a usable keychain nothing is saved and the command exits with code 1 as `keychain_unavailable`. |

Saving does not start, stop, or replace a connection. A connection that is already up keeps running as it is, and the saved settings apply the next time the connection starts; the command says so. The settings are saved in the same file as the board's own, so the board and the command always show the same values. `setup remote` accepts `--json` and takes no `--project`; it cannot be combined with the options of `setup`.

The server gives the passcode only to the local address of your PC, so it is printed to the person running the command and never travels through ngrok. If an agent pastes it into a chat, everyone who can read that chat can open the board for as long as the connection is up. Stop the connection when you are done; see the [remote access guide](../watch/remote-access).

The background server writes its output to `serve.log` in the data folder. The file is readable only by you, because it holds the phone passcode, and it is replaced at every `serve -d`. If the background server cannot start (for example the port is in use), `serve -d` exits with code 1 and shows the reason. The server does not restart by itself after a reboot.

If a command started the running server, `serve -d` keeps that server running instead of starting a new one: it no longer stops by itself, and nothing it serves is interrupted. This needs no `--port` or `--monitor` that differs from the running server. A foreground `agboard serve` exits with `already_serving` and points to `serve -d`.

If a server you started is already running, or the options differ, `serve -d` asks in the terminal whether to stop it and start a new one. Answer `y` to replace it; the new server uses the `--port` and `--monitor` of this command, not those of the old server, and with `--monitor ngrok` it gets a new passcode. Any other answer leaves the running server as it is and exits with code 0. With `--json`, or when the command does not run in a terminal, nothing is asked and `serve -d` exits with code 1 (`already_serving`).

## Setup and update {#setup-and-update}

`setup` creates the data folder and installs the Agent Board plugin (the Skill and the Hook) for Codex, Claude Code, or both. `update` moves an installed plugin to the version of the command. What they ask and change is in [Working with agents](../delegate/agents#set-up-your-agents).

```sh
agboard setup
agboard setup --agent codex --dry-run
agboard setup --agent all --yes --json
agboard update
agboard update --yes
```

| Command | What it does | Exit codes |
| --- | --- | --- |
| `agboard setup` | Creates the data folder, asks which agents to set up, shows the plan, and after you answer `y` installs the plugin, lets the agents use the shared folder, and trusts the Agent Board hooks in Codex. Needs no project. | `0` success, nothing to change, or a cancel. `1` an agent failed, or no agent could be set up. `2` bad command line, or missing options without a terminal. |
| `agboard setup remote` | Saves the remote access settings: the ngrok domain, whether it is on, and the token. Needs no project. See [Save the remote access settings](#save-the-remote-access-settings). | `0` success. `1` the keychain or the settings file cannot be used. `2` bad command line, an invalid domain, or no option without a terminal. |
| `agboard update` | Moves the plugin of every agent that has it to this version and trusts the new Codex hooks. Shows the plan and asks first. Needed after an upgrade only when the automatic update cannot do it (Codex hook trust) or to repair the plugin; see [Update the plugin](../delegate/agents#update-the-plugin). | `0` success, nothing to update, or a cancel. `1` an agent failed. `2` bad command line, or missing options without a terminal. |

`setup` installs the plugin again only when it is missing or its files differ from the ones your `agboard` ships; `update` always reinstalls it.

Both commands take these options:

- `--agent codex|claude|all` chooses the agents. Without it, `setup` asks on a terminal, and `update` takes every agent that has the plugin.
- `--yes` agrees in advance, including the trust of the Codex hooks.
- `--dry-run` shows the plan and installs, creates, and changes nothing.
- `--json` prints machine-readable output.

On a terminal, plain `agboard setup` also offers to set up remote access after the plugin is installed: it asks whether to do so (the default is no), and then asks the same questions as `agboard setup remote`. Skip it and nothing is asked again. It is not offered without a terminal, with `--json`, with `--yes`, or with `--dry-run`.

Neither command waits on a pipe. Without a terminal, or with `--json`, `setup` needs `--agent`, and both need `--yes` or `--dry-run`; otherwise they exit with `2`. An agent whose command is not on `PATH` is skipped with the reason. Failure reasons go to the error output. See [Data and backups](../operations/data#set-up-the-shared-folder) for the settings files they change and how they back them up.

## Skill text {#skill-text}

`agboard skills` prints the instructions of the `agboard` skill, and `agboard skills <topic>` prints one reference or template: `project`, `language`, `files`, `requests`, `work-loop`, `questions`, `file-format`, `planning`, `fixed-epic-bodies`, `drafts`, `phone`, `task-template`, `epic-template`, `bug-epic-template`, or `enhancement-epic-template`. The plugin's `SKILL.md` runs `agboard skills`, so the agent always gets the instructions of the `agboard` you have installed. The command prints Markdown, writes nothing, starts no server, and always exits `0`; a name that is no topic prints the list of topics.

## Output and confirmation

Add `--json` for machine-readable output. The help text, errors, and JSON values are always in English, whatever language the browser uses.

Deleting a task, epic, or project, and emptying a project with `init`, needs a person's confirmation in a terminal. Agents must ask a person to do it.

## Next

- [Working with agents](../delegate/agents): where these commands fit in the work loop.
- [Troubleshooting](../operations/troubleshooting): what an error code means.
