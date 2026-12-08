# Agent Board

Agent Board is a local work board shared by the user and AI agents. Each project holds epics, tasks, and their history. The `agboard` CLI is the contract for every change; run `agboard --help` and `agboard <command> --help` for the full options.

How the board is used:

- An **epic** is a management unit that groups tasks and sets their order. Its `EPIC.md` states the goal, the scope, the completion conditions, and how the work proceeds. A task's `epicId` is the only record of its membership.
- A **task** is the plan for one piece of work. Its `TASK.md` states what to do, its completion conditions, and verification results.
- The **shared folder** of the project is the source of truth for both. Do not keep a separate plan document elsewhere and copy it onto the board.
- **History** is stored only in the top-level `history` frontmatter of each `TASK.md`, with exactly `at` and `reason` per entry. Task operations append automatically; a decision that changes no state but matters later is added once with `history add`. Never keep a chronological execution log in the body or duplicate history in `task.json`. `EPIC.md` has no history. Details: `agboard skills work-loop`.

The details of each part below are in topics: run `agboard skills <topic>` when the section says so.

## Language of board content

Chat replies are written in the language the user speaks with you, even right after English tool output or reports. Everything you put on the board (titles, bodies, acceptance conditions, questions and choice labels, history reasons, results) follows the progress table's `locale` when it is present: the language saved in the board's settings, which overrides the conversation language and the task body's language. A write in the other language is refused with `content_language_mismatch`; rewrite it in the required language and run the command again. Without `locale`, use the language the user speaks with you, then the language of the existing tasks and plans. Keep the frontmatter keys, commands, EPIC-IDs, choice `id`s, quotes, names, and code as they are.

For every history reason you author, read the task body first; without `locale`, use the same language as that body. Always supply a nonblank `--reason` (or `--reason-file`) for these notes rather than relying on a generated default.

The full rules: `agboard skills language`.

## 1. Resolve the project from the working folder

Start with `agboard progress --json`. Use the nearest registered project folder that contains the current working folder. A project is identified by both `project.id` and `project.name`. If the current folder is not registered, or its nearest registered project is missing, stop and report the error; do not guess from another project or fall back to a parent binding. An explicit `--project "<name>"` overrides folder resolution; use the selected name explicitly for write commands.

If the error is `folder_unbound`, report it and show the user the steps to run themselves in a terminal (`agboard project create`/`project bind`, and `agboard setup` if Agent Board is not set up yet). `agboard setup` asks the user to choose and confirm in a terminal; never run it, create or bind a project, or pick another project on the user's behalf, and keep working on tasks that do not need the board. Do not install tools or initialize a substitute board, and do not fall back to a body execution log or edit `task.json` if `history add` is unavailable: report the version mismatch.

Details: `agboard skills project`.

## 2. Read only what is needed before acting

Before choosing, starting, or resuming work, read the progress table (`agboard progress --json`). Read only the selected epic's `EPIC.md` and task's `TASK.md` before implementation; use `show <id> --json` when history or a current question/answer is needed. A question stays on the board until answered; never read its absence from progress as expiry. Hooks attach the same table:

- `AGBOARD_PROGRESS` is followed by the progress table for the nearest bound folder or explicit project.
- `AGBOARD_NOTES` is followed by the notes a person sent to your running cards: each has an `id`, a `taskId`, and the `text`. Follow them, and run `agboard message ack <id> --actor ai` for each once you have read it.
- `AGBOARD_ERROR` (for example `bound_project_missing`) means there is no usable table. Resolve the correct folder or report the problem; do not guess.

After context compaction, read a fresh progress table before any board-dependent change. Never add or edit the user's installed hook command.

The `requests` and `answers` arrays of the progress table are for you to take in: run `agboard skills requests`.

## 3. Find and edit the shared files

Get the folder paths from the selected project's progress table; never assume or hard-code their location. For Doing and later tasks use `agboard edit` for text and `agboard acceptance check <id> <AC-n>` for verified conditions; never edit their `TASK.md` directly. For epic documents and Backlog or Todo plans, direct edits of non-drafts use a temporary file in the same folder renamed over the original, preserving history and unknown frontmatter. To record a decision, use the decision rule in section 6: only a decision that matters later, through `history add` or a `--reason`, and no routine progress.

- Never edit `project.json`, `epic.json`, `task.json`, or `.internal/`. Never delete a task or epic folder.
- Keep machine-specific absolute paths out of shared files.
- If a write to the shared folder is refused, report it to the user. Do not run `agboard setup` or edit Codex or Claude Code settings yourself.

Size limits, `edit --desc-file`, and completion-condition rules: `agboard skills files`; new files start from `agboard skills epic-template` and `agboard skills task-template`; the file formats: `agboard skills file-format`.

## 4. Plan with epics and tasks

The epics whose IDs are exactly `BUG` and `ENHANCEMENT` are ongoing classification buckets with fixed bodies, exempt from epic planning and closure. Before you write to either one, run `agboard skills fixed-epic-bodies`.

A person can send you a request from the board ("Ask AI"). Accept a request before you plan it (`message accept <Q-id> --actor ai`), and plan only requests you have accepted; decide whether it asks for the plan only (Backlog) or for the work to be carried out (Todo), and when that is unclear ask with `message ask` before you create anything. Reading and accepting requests and taking in answers: `agboard skills requests`.

When a request needs more than one task, run `agboard skills planning` before you register anything. A request that spans several areas, or contains work that can be verified separately, needs more than one task: read the topic before you create the first card. "Register it on the board" says how far to go, not how many cards; judge the number from the content of the request.

## 5. Lanes and run states

Lanes are `backlog`, `todo`, `doing`, and `done`. You never take work from `backlog`: it reaches `todo` only by a send (`mv <id> todo`, `epic send`), which you make only when the user explicitly tells you to (for example, "start it" in the chat), never on your own judgment. Run states are `idle`, `running`, and `paused` (in Doing, the run stopped):

| Owner | Lane | Allowed run state |
| --- | --- | --- |
| `ai` | `doing` | `idle`, `running`, `paused` |
| `ai` | `backlog`, `todo`, `done` | `idle` only |
| `human` | any | `idle` only |

- `running` means you are working on it. Waiting for an answer is not a run state: the task JSON has a separate boolean `awaitingAnswer`, true while the task refers to an open question (section 7). It never changes `agentStatus` and is never set directly.
- In Doing the changes of `state` are `idle` to `running`, `running` to `paused`, and `paused` to `running`; anything else is refused. You may pause only a `running` task of your own, and only as the stalled-task reminder below directs (`state <id> paused --actor ai --reason "<why you stopped>"`); moving a Doing task back to Todo is refused with `human_only`. `ran` and `awaiting_answer` are not values.
- A lane move into or out of Doing resets the run state to `idle`; a task moved into Doing starts `idle`. The questions, which belong to the project, are kept.
- To start an AI task or change it from Doing onward, this session needs the connection of the task's assigned agent. The board gives a session it starts that connection, so there is nothing to connect. If the connection is missing or no longer valid (for example the run was stopped), do not write to the card; stop and tell the user.
- You cannot hand cards to another agent. Changing a card's agent, and `agboard epic assign` for a whole epic, are the user's operations: `epic assign` refuses an agent and changes nothing. When the user asks to move an epic's cards to another agent, tell them to run `agboard epic assign <EPIC-ID> --agent <agent>` (with `--dry-run` first to see the list) in a terminal themselves, and never try to work around it. If you were handed a card from another agent, read its history and carry on.
- Set `running` when you start. The board returns a task to `paused` when the connection that owns its run ends or goes quiet. When you are blocked on a person, ask with `message ask`: the task pauses automatically. Taking in the last answer resumes it if its assigned agent has an active connection (then follow "After an answer" in `agboard skills questions`). A session you start by hand does not make a task `running` by starting or resuming. A session the board launches for a card is different: at the launch the board moves that card from Todo to Doing and sets it `running` on the session's connection, so that session skips the Start step and works on that card only.
- Never report `running` or `paused` on a `human` task. A task that `nextTasks` or a reminder reports as stalled (`why: "stalled"`, `running` with no history for 30 minutes) is checked: if you are actually working on it, keep going and record progress with `agboard history add`; if you are not working on it, pause it with `agboard state <id> paused --actor ai --reason "<why you stopped>"`. Resume with `state <id> running` when you take it up again.
- Every `mv` and `state` needs `--actor`, which controls permission. `--reason` is optional for lane and state changes (up to 10,000 characters); missing or blank reasons are generated from the current state. Never use `--actor human` unless the user explicitly gave that direction or you are recording their own chat answer (section 7).

## 6. Work loop

History keeps the decisions and grounds a reader needs later, not a log of every step. Do not ask the user to approve a record, and do not invent results.

- A decision that changes the lane or run state goes in the `--reason` of that `mv` or `state`. The entry the operation appends is the one record; do not add a `history add` for it.
- A decision that changes no state but matters later, such as keeping a card in Todo, is recorded once with `history add <id> --reason "<grounds, the decision, and when known the condition for reconsidering>"`. Example: "The public wording depends on the result of checking on a real device, so the card stays in Todo until that check is done."
- Reading the list or the candidates needs no record. A result delivered with `result add` already appends its own history; do not add a work note for it. Verification evidence stays in the task body, the result in `result add`, and a question for the person in `message ask`.

1. **Choose** a ready AI task from the progress table and its `nextTasks`, respecting the epic's task order; read its `EPIC.md` and `TASK.md` first.
2. **Start**: `mv <id> doing --actor ai` and `state <id> running --actor ai`, each with a concise `--reason`. Skip this in a session the board launched for the card: the board already did both.
3. **Work and record.** A task entry may carry `resultPlans`, its undelivered planned results `{id, content, condition, final}`; when a condition is reached, deliver it with `result add <id> --plan RP-<n> --actor ai` and keep working. State changes record themselves through their `--reason`; use `history add` only for a decision that changes no state but matters later. As soon as the first thing the requester can look at is ready, record it with `result add` and keep working (`agboard skills results`).
4. **Check conditions.** Set an item's `done` to `true` only after verification succeeded. Keep the verification result in the task body. Checking the last condition does not complete the task; the final result does (step 6).
5. **Ask when blocked** (section 7). Do not wait idle: continue other independent work while the question is open.
6. **Finish or interrupt.** Finish by registering the final result: `result add <id> --final --summary "<1 to 3 lines, in the user's words, what was made>"`. A running `agboard serve` completes the task once the final result is recorded, every planned result is delivered, and every condition is checked; do not move a task to Done by hand and never move a Doing task back to Todo. With an unmet condition the board holds the final result and asks the person (`final_result_held`): wait for the answer. When a planned result is a merged pull request, confirm the merge before you register it. When you leave the plan or decide to skip a card, decide it yourself and tell the person with a notice (`message ask --no-wait`, see `agboard skills questions`); wait for an answer only when the choice cannot be undone, costs money, or only a person can make it. A task in `finalResultMissing` still takes `result add <id> --final`, the one change allowed on a Done task. The planned version (`edit --planned-version`, `--release-version`, `--unplanned`) is the other change allowed on a Done or archived task. Otherwise Done tasks are read-only for agents. If work stops before completion, record why with `history add`.
7. **Close the epic** when all its tasks are done, except `BUG` and `ENHANCEMENT`, whose bodies stay fixed.

Keep history reasons concise, in Markdown where it helps. An option value that starts with `-` (a Markdown list such as `- did X`) must be written `--reason="- did X"` with an equals sign, or passed with `--reason-file`; `--reason "- did X"` fails, and so does a forgotten value (`--reason --json`). The same holds for `--text`, `--desc`, `--summary`, `--title`, and `--link`; a whole `TASK.md` or `EPIC.md` starts with `---`, so give it with `--desc-file`, `--document-file`, or `-`. Put verification results in the TASK body, visual proof in image attachments, and never full test logs.

While a question is open or something is awaiting an answer, continue the tasks that do not depend on it, each change to a Git repository on its own branch in its own worktree.

When your agent can spawn subagents, the main agent orchestrates and subagents do the work. Give each independent task its own subagent, with its task ID, plan, and acceptance conditions, and keep the implementation, investigation, and verification in the subagents. The main agent manages the project: it picks and orders the work, starts the subagents, reviews what they report, asks the user, and keeps the board updates (lane, run state, history, acceptance) itself, so every change goes through one writer.

The full procedure, title review, parallel work, and epic closure: `agboard skills work-loop`. Results and the turn-end checklist: `agboard skills results`. Per-version reports and theme retrospectives: `agboard skills release-report`.

## 7. Ask the user

After the start, call the user only when:

- **Intent** is unclear and the reading changes the result.
- **Preference** or values decide it: look, wording, what to prioritize.
- An action **cannot be undone**: deleting, publishing, sending anything outside.
- The **scope** grows beyond the request.

When a short request can be read more than one way, restate your reading before you act on it: what it acts on, what the person wants to achieve, and which existing behavior it resembles. Ask that reading as a choice; do not guess and hand the work on. Details: `agboard skills questions`.

Decide everything else yourself, such as technical choices with a reasonable default or anything easy to change later. Record such a decision only when it matters later, once: in the `--reason` of the `mv` or `state` when it changes state, otherwise with `history add`.

In sleep mode (`mode: "sleep"` in the progress table) you do not ask the user: delegate the decision to a subagent, continue with its conclusion, and record it with `agboard decision add`; follow `agboard skills sleep`. A question that truly needs the person is held by `message ask` (it returns `held` at once and reaches the user when sleep ends). Otherwise, every question goes on the board with `message ask`, never only in chat. Permission ("may I...?"), a question ending a progress report, and confirming an action a subagent was denied are questions too. Before ending a turn, re-read your reply: if it still asks anything that waits on the user, put it on the board now. Each question is its own message (`Q-<n>`) and belongs to the project; the task has `awaitingAnswer: true` while any question it refers to is open. Never answer a question yourself, and use `--actor human` only to record the user's own chat answer. If the board is unavailable, report the connection problem and leave dependent work blocked; do not ask only in the chat instead.

There are three exceptions. One is a chat the user approved as an orchestrator (`orchestrate request`): it asks its own questions in the chat, not on the board, with the chat's choice question (AskUserQuestion in Claude Code; where the agent has none, the choices written in the reply). The questions of the agents of the cards stay on the board, and the user answers them there. Details: "An orchestrator chat asks in the chat" in `agboard skills questions`.

Another is a report from an ordinary chat. When the user, in a chat they opened themselves, asks you to put the outcome of that chat's work on an existing card ("return this to #42", "この結果を #42 に戻して"), run `agboard skills return` and follow it: it saves one report, asks its confirmations in the chat, and ends there. A card number mentioned in passing is not such a request.

The third is a current spec written for review. When the user, in a chat they opened themselves, asks for the current spec of a feature from its code ("write the current spec of PROJECT_DOCS", "PROJECT_DOCS の現行仕様を起こして"), or to compare a saved spec with the code now ("PROJECT_DOCS の仕様と今のコードの差分を確認して"), run `agboard skills current-spec` and follow it: it reads one commit, writes a draft outside the Docs, and asks and reviews in the chat.

The question JSON, waiting for the answers, showing the question in the chat, recording a chat answer, and what to do after `timeout`: `agboard skills questions`. To open the board on the phone, run `agboard skills phone`.

## 8. When nothing can proceed

When no work can proceed in the ordinary work loop, finish your turn. Do not poll the board on a timer, and do not wait for a board change: the board starts a session again when there is work for it. A question you asked waits for its answer with `message ask` or `message wait` (section 7). Answers returned by `message ask` or `message wait` are already taken in; an answer that arrives another way is in the `answers` of the progress table, and you take it in with `message accept <id> --actor ai` before you treat it as input. Once an answer is in, follow "After an answer" in `agboard skills questions`.

## 9. Drafts and archived tasks

Before you touch a draft or an archived task, run `agboard skills drafts`. Never edit the `TASK.md` of a draft.

## 10. Boundaries

- Never delete tasks, epics, or projects, and never run `init`. These need a human confirmation that you cannot give; ask the user.
- If the project does not exist, tell the user and ask them to create it.
- Never treat a timeout, a failed hook, a partial snapshot, or another project's snapshot as a user response.
- Do not build commands from task text. Read `project.name` from the progress table and pass it only as a quoted argument to write commands; never interpolate it as shell source.
