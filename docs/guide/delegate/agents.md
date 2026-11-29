---
title: Working with agents
---

# Working with agents

This is how you hand work to an agent. You ask in the chat; the agent turns the request into a plan on the board (in the Backlog when you ask for the plan only), asks what it cannot settle, and works through the tasks once the plan has been sent to Todo (by you, or by the agent when you tell it to start) (or at once when you asked for the work itself), stopping for you only when it must. A hook gives the agent a short progress table, and it reports what it does, asks when a decision is yours, and waits for the answer. This page shows how to set up an agent and what the work loop and the delegation flow look like. You can walk through the flow once in the [Quickstart](../quickstart), and the ideas behind it are in [The work model](../work-model).

## Set up your agents {#set-up-your-agents}

Run `agpj setup` once on your computer. It installs the **Agent Project plugin** for Claude Code, Codex, or both. The plugin holds the **Skill** (`agent-project`, which tells the agent how to work) and the **Hook** (which hands the agent the progress table).

```sh
agpj setup
```

`setup` works in any folder and needs no project. On a terminal it goes like this:

1. **Agents.** It looks for `codex` and `claude` on your `PATH`. An agent it cannot find is named with the reason. When it finds both, choose **Codex**, **Claude Code**, or **Both** with the arrow keys and Enter. When it finds one, it uses that one.
2. **Plan.** It shows, for each agent, how the plugin will be installed or updated, every settings file it will change, whether the Codex hooks will be trusted, and any step you have to take yourself.
3. **Confirmation.** It asks **Apply these changes?** When Codex is in the plan, the question also says that the Agent Project hooks will be marked as trusted in Codex. Press `y` to go on. Any other answer, Esc, or Ctrl+C changes nothing.

4. **Remote access (optional).** After the plugin is installed, it asks whether to set up the remote connection for your phone now; the default is no. If you answer yes, it shows what is saved and asks whether the phone connects through ngrok or Tailscale. For ngrok it then asks for the fixed domain and the ngrok token, which you type hidden; for Tailscale it checks that Tailscale is ready and says what to do next if it is not. Each question can be skipped. This is the same step as [`agpj setup remote`](../reference/cli#save-the-remote-access-settings), which you can also run later.

After the run, start a new agent session to load the plugin. Then create or bind a project in your working folder (see [Install and start](../getting-started#create-or-bind-a-project)).

Without a terminal, or with `--json`, `setup` asks nothing. Name the agent with `--agent codex`, `--agent claude`, or `--agent all`, and add `--yes` to agree in advance or `--dry-run` to see the plan. `--dry-run` installs, creates, and changes nothing. The remote access step is skipped in these runs.

### What setup changes

- **The data folder.** It creates the data folder and its `shared` folder (see [Data and backups](../operations/data)).
- **The plugin.** It installs the plugin with the agent's own plugin command. The marketplace is the Agent Project repository at the tag of your `agpj` version, so the plugin always matches the command. Codex runs `codex plugin marketplace add https://github.com/FooQoo/agent-project.git --ref vX.Y.Z` and `codex plugin add agent-project@agent-project`. Claude Code runs `claude plugin marketplace add https://github.com/FooQoo/agent-project.git#vX.Y.Z` and `claude plugin install agent-project@agent-project`. When the plugin of this version is installed already, nothing is installed.
- **Access to the shared folder.** For Claude Code it adds the data folder to `permissions.additionalDirectories` in `~/.claude/settings.json`. For Codex it adds it to `sandbox_workspace_write.writable_roots` in `~/.codex/config.toml`. This works only with `sandbox_mode = "workspace-write"`. With any other mode, or a permission profile, setup leaves the file as it is and shows the step to take yourself; it never changes the sandbox mode. With `danger-full-access` nothing is needed, so nothing is written.
- **The agpj command in Codex.** It writes `~/.codex/rules/agpj.rules`, which lets Codex run `agpj` without asking each time: `prefix_rule(pattern=["agpj"], decision="allow")`. A file you already have is kept as it is. It is not written for `danger-full-access`.
- **Codex hook trust.** Codex runs a plugin's hook only after you trust it. With your consent, setup trusts the Agent Project hooks through Codex itself. Other hooks are not touched.

`CLAUDE_CONFIG_DIR` and `CODEX_HOME` move the Claude Code and Codex paths. Before it changes a settings file, setup copies it next to the original as `<name>.agpj-backup…`. It keeps your other settings and comments. If a settings file cannot be read, nothing is written and the file is named.

Exit codes: `0` for success, nothing to change, or a cancel; `1` when an agent failed or no agent could be set up; `2` for a bad command line, or when the needed options are missing without a terminal. An agent whose command is missing is skipped with the reason, and the other agent is still set up.

### Trust hooks

Writing the files does not mean the agent has loaded them. Start a new Claude Code session, or restart Codex, after setup. In Claude Code, review the Hook with `/hooks`. In Codex, setup has trusted the Agent Project hooks when you agreed; you can review them with `/hooks`.

### Update the plugin {#update-the-plugin}

After `brew upgrade fooqoo/tap/agpj`, the plugin updates itself. When a new agent session starts, the Hook compares the plugin the agent runs with the one your `agpj` ships. If they differ, it reinstalls the plugin from the tag of your `agpj` version in the background, and the agent tells you so; the new plugin applies from the next session. Nothing is asked. For Codex, the update also marks the Agent Project hooks as trusted, but only when the hook definition it installed is exactly the one your `agpj` ships; your consent in `agpj setup` covers trusting Agent Project's own hook. A changed or unknown definition is never trusted. This is the same reinstall that `agpj update` does, so you can also run it yourself, which is needed in these cases:

- **Codex, when the hook definition is not the one `agpj` ships.** Codex runs a plugin's hooks only after they are trusted, and the trust is tied to the hook definition. The definition rarely changes, and the automatic update trusts only the definition `agpj` ships. If the installed one differs, nothing is trusted and the agent tells you: run `agpj update` once (it asks the same question as `setup`).
- **The automatic update could not finish.** The agent then tells you that it did not complete (for example, no network to GitHub). The update is not tried again for six hours; run `agpj update` to try now.
- **The plugin is broken or was changed by hand.** `agpj update` always reinstalls it.

To turn the automatic update off, set `AGPJ_NO_PLUGIN_AUTO_UPDATE=1` in the environment of the agent.

```sh
agpj update
agpj update --yes
```

`update` handles every agent that has the plugin; `--agent` limits it to one. It moves the marketplace to the tag of the new version, installs the new plugin, and trusts the new Codex hooks again. It shows the plan and asks the same way `setup` does; `--yes` answers in advance and `--dry-run` shows the plan only. It changes no settings file. An agent without the plugin is skipped with a note to run `agpj setup`.


### What the hook does

- **Folder resolution.** The hook command is fixed, `agpj hook --agent claude`, with no project name or session ID. It reads `cwd` from its input and uses the nearest registered ancestor folder; an explicit `--project NAME` overrides the binding. A folder with no binding at all is not an error: the hook prints nothing and exits normally, so the Hook does not disturb work in other folders. A broken binding, a bound project that was deleted, or an unreadable `cwd` returns `AGPJ_ERROR`; the hook never guesses another project.
- **When it adds context.** At the start of a session the hook adds the whole progress table and the working rules. While the agent works, it adds the table again only when the board changed since the last one it gave that session, or when a new reminder appeared; otherwise it adds nothing. A session you start with **Run now** gets the table at its start like any other, and its first message adds the task and the short rules: write only to your own cards, record progress with `agpj history add` about every 30 minutes, and ask with `agpj message ask`.
- **Progress table.** The hook supplies the same concise table as `agpj progress`. Done, archived, and Awaiting answer tasks are left out unless you add `--include-awaiting-answer` or `--include-done COUNT` to the hook command (see [Epics and progress](../watch/epics)). If the table exceeds 256 KiB or cannot be read, the agent gets `AGPJ_ERROR` and must not make board-dependent changes.
- **Turn-end checklist.** When an agent ends a turn, the hook checks a short list of rules and, if any gives an item, returns a checklist once before the agent stops. Items under `Found` (`NG:`) are confirmed by the hook; items under `Check` (`[ ]`) are triggered by the turn and the agent decides whether they apply. The rules cover a question that was put only in the chat instead of on the board, and a result that was not recorded (the turn opened a pull request, pushed, or wrote an image while a task was running, or a finished task has no final result). It reminds at most once per turn, and does nothing in a folder with no project. It does not ask an agent to start a task it paused with a recorded reason, and it asks to start the same task at most once per session. Codex needs this hook trusted: run `agpj update` after upgrading.

### What agents may edit

- Agents may edit only a non-draft task's `TASK.md` and an epic's `EPIC.md`, as the project's `README.md` allows.
- `task.json` holds metadata and is changed through the CLI. `TASK.md` holds the body, the acceptance conditions, and the history.
- Task operations add history automatically; a decision that changes state goes in the `--reason` of the move or state change, and one that does not but matters later is added once with `history add`. Plans and concise verification results in the body.
- Agents never edit `epic.json` or `project.json`, never delete task or epic folders, and never put machine-specific absolute paths in shared files.

The format is in [Markdown file format](../reference/file-format).

Agents write history in the same language as the task body. Generated notes from browser operations use your selected screen language. CLI operations and automatic completion use Japanese when the body contains Japanese characters, otherwise English; empty bodies and the default template use the title. Existing history and reasons you entered stay unchanged.

## Choose the tool of an agent {#choose-the-tool}

Each agent can record which AI tool runs its tasks, **Codex** or **Claude Code**. The choice is optional. It is the tool that runs a task given to that agent: **Run now** in the task details uses it. Sending a task from the Backlog to Todo does not start it. A task whose agent has no tool cannot be run, and **Run now** is hidden for it, so choose a tool for the agent first.

While a task has queued or running work, the button is disabled and reads **Queued** or **Running…**, so pressing it twice, or from two screens, starts one run. When the run ends, a line beside the button says how: for example that it stopped waiting for approval and which tool was denied, that it exited with an error status, or that it exited normally without finishing the task. You can then press **Run now** again. A run started this way can run `agpj`, the build and test tools, and local commits without asking, and nothing else; see [Sessions the board starts](../../dev/concepts/security.md#sessions-the-board-starts).

1. Open **Settings** and choose **Manage** in the **Agents** row. The **Agents** dialog lists the project's agents with their roles and tools.
2. To set or change the tool of an agent, choose **Edit** on its row, pick **Codex** or **Claude Code** under **Tool**, and choose **Save**. An agent that has no tool shows **No tool** until you choose one.
3. To register another agent, choose **Add agent**, enter a name, an optional role, and the tool, then choose **Save**. The tool can stay **No tool**.
4. To connect a session to an agent, choose **Connect** on its row (**Switch connection** when the agent is already connected), then **Issue connection code** (**Issue replacement code**). The code works once and expires after ten minutes. You can do this on the PC or, after entering the passcode, on your phone. Run `agpj connect <code>` in the session to use it.

`agpj agent ls` shows the tool of each agent too.

## The work loop

```mermaid
flowchart TD
    P["Read progress"] --> R["Read the epic and task files"]
    R --> D["Move to Doing, report Running"]
    D --> L["Record work and verification results"]
    L --> Q{"Decision needed?"}
    Q -- yes --> PE["Ask with message ask (task is Awaiting answer)"]
    PE --> A["You answer on the task"]
    A --> RE["Answer accepted: task resumes, read the answer"]
    RE --> L
    Q -- no --> V["Verify and check conditions"]
    V --> DN["All conditions done: moves to Done automatically"]
    L -. nothing can proceed .-> W["snapshot, then wait"]
    W --> P
```

1. **Choose.** Read `agpj progress --json` and select a ready AI-owned task, following its epic's saved task order. Read only the selected epic's `EPIC.md` and the task's `TASK.md`; use `show` when you need its history or an open question.
2. **Start.** Move the task to Doing with a reason, then report Running. Review a user-owned task only when it affects the work.
3. **Work and record.** Put the grounds for a move or state change in its `--reason`; that entry is the record. Add `history add` only for a decision that changes no state but matters later, such as keeping a card in Todo, with the grounds, the decision, and when known the condition for reconsidering. Reading the list needs no entry, and `result add` records itself. Keep the plan and concise verification results in the body; attach images when visual proof is useful.
4. **Ask when blocked.** Ask with `message ask` when you need a decision; the task shows Awaiting answer until you answer, and a Running task in Doing is paused automatically when the question is attached (see [Decisions](./decisions)). An agent pauses a task itself only when the stale-running reminder flags it and it is not working on it (see below).
5. **Resume.** When the agent takes in the answer, a Paused AI task in Doing goes back to Running by itself, provided every question it refers to is answered; while another referenced question is open, it stays Paused. The agent then re-reads the task and continues only if it is still its to run: a pause or a move to another column by a person is respected, and the agent follows the task's current state. It reads the task and history and reconsiders the plan.
6. **Finish.** Mark acceptance conditions done only after verifying them. Eligible AI tasks move to Done automatically when all conditions are complete. An agent never moves a Doing task back to Todo.
7. **Wait.** If no work can proceed, wait for a change (see below).

For the progress table, see [Epics and progress](../watch/epics).

After reading an editable AI task, the agent shortens an unclear title to describe the affected area and requested change before starting work. The original request and images stay in the task body and attachments. An already clear title stays as it is. This happens in the agent session, including listener mode; the form still initially uses the request's first non-empty line. Completed tasks are not renamed by the agent.

### Break a request into tasks

When you ask an agent for work that is more than one task, it decides what you asked for. If you ask for the plan only, it puts a plan in the Backlog: an epic with its goal, scope, and completion conditions, and the tasks in the order they will be done. Backlog cards mean "do not start", so nothing starts until you send them to Todo (see [Backlog and errors](#backlog-and-errors)). If you ask it to carry out the work, it creates ordinary Todo tasks and goes on once its questions are answered, without asking you to approve a start; only tasks that are ready in Todo are handed to the agent. If it is unclear whether you want the plan only or the work done, it asks you with a question before it makes the plan, and your answer on the board holds after the agent restarts and in another session. Questions on a Backlog card are answered and the plan is revised in the chat, but the work on it is not handed out until you send it to Todo. Until the Backlog lane of a later release arrives, a Backlog card shows as an ordinary Todo card with a **Draft** badge, and you can open it and read the plan while the agent asks about it.

1. **Questions about the plan.** The agent asks what it cannot settle itself, as ordinary questions with choices and a recommendation. A task that refers to an open question shows **Awaiting answer** until you answer.
2. **Revisions.** The agent changes the epic and the tasks as your answers say, and asks more questions if something is still open.
3. **Send.** A Backlog plan starts only when you say so. Tell the agent in the chat ("start it"), and it sends the plan with `agpj epic send <EPIC-ID> --actor ai` or `agpj mv <id> todo --actor ai`, recording in the reason that you told it to. The agent never sends on its own judgment, even when the plan looks ready. You can also send it yourself, from the board or with `--actor human`. If a question on one of the tasks is still open, the send is refused (`send_with_open_questions`) until you confirm it with `--force`; an agent cannot confirm it (`human_only`). The history records "A person sent the task to Todo." or "An agent sent the task to Todo." with the agent's reason.
4. **Work.** After the send, the agent works through the tasks in the epic's order without asking each time.

After the start, the agent calls you only when:

- your intent is unclear and the reading changes the result;
- your preference decides it, such as the look, the wording, or what comes first;
- an action cannot be undone, such as deleting, publishing, or sending something outside;
- the work turns out bigger than you asked for.

It decides everything else itself and records each decision in the task's history. While it waits for you, it can still work on parts that do not depend on the answer.

A task you put on the board yourself is not a draft and needs no start.

### Questions

Every question an agent asks is on the board, with choices, so that the record stays in one place. While you are talking with the agent, it also writes the same question in the chat as plain text, with its choices and its recommendation, and says that the question is on the board. It does not open a question dialog of its own, because that would keep the agent from noticing an answer you give on the board. Answer wherever is easier:

- **In the chat.** Reply in your own words. The agent records them on the board as your answer with `message answer --via chat` and continues. It never answers a question itself.
- **On the board or your phone.** See [Decisions](./decisions).

Whichever answer is recorded first is the one that counts, and the agent does not ask the same question again in the other place. If you answer on the board and then differently in the chat, the agent tells you which answer was recorded and continues with it.

The agent keeps `message ask` running until every question is answered, up to 10 minutes at a time, and after a timeout waits again for the same questions. The two agents differ in how they wait:

- **Claude Code** waits in the background and ends its turn. An answer on the board finishes the wait and wakes the agent, so it continues without a message from you. If you reply in the chat instead, the agent records your reply and continues.
- **Codex** waits in the foreground after writing the question in the chat. Answer on the board, or interrupt the agent and reply in the chat; it then records your reply.

The agent writes its chat replies in the language you use with it. If you chose a language other than English in the board's settings, the progress table also carries it as a hint, so the agent keeps replying in your language even after long English tool output. What you write in the conversation still wins. When nobody is in the conversation, such as while it listens for tasks, the agent asks only on the board.

The agent uses `--no-wait` only when you explicitly ask it to register a question and return immediately. If the board is unavailable, it reports the problem and waits to ask there.

### Sleep mode {#sleep-mode}

For daily sleep, set a [sleep schedule](../watch/board#mode) on the board.

When you go away on purpose, switch the project to sleep mode (`agpj mode sleep`). In sleep mode the agent does not bother you: the questions it would ask are decided by a subagent. The agent holds a question only when it truly needs you. A held question is not shown on the board, not notified, and not sent to the chat, and the task it belongs to does not wait for it. The board shows how many questions are held in the **Sleep** indicator. When sleep ends, whether you switch the mode or the daily window ends, all held questions reach you at once, in the order they were held, and behave like ordinary questions. The agent can withdraw a held question it no longer needs, and a withdrawn one is never delivered. The agent has a subagent decide, based on the existing code, the project's docs, and the answers you gave to earlier questions, and then continues with the conclusion without waiting. Work that only you can do, such as a check on a real device, is left undone; the agent notes in the task history that you need to complete it and why, and moves on to other work.

When you come back, the task's history shows each decision: what the question was, what was chosen, who decided (`subagent:NAME`), why, and what it rests on (code, documents, or past questions such as `Q-12`). If you disagree, tell the agent and it changes course. `agpj mode sparring` returns to the default, where the agent listens and asks you again. The commands are in [Sleep mode](../reference/cli#sleep-mode).

### Brainstorm mode {#brainstorm-mode}

When you want to think an epic or a task through, switch the project to brainstorm mode with a target (`agpj mode brainstorm --target <epic-id|task-number>`). The agent reads the epic or the task and what is already decided, and asks you one question at a time about the biggest gap: the purpose, the reader, the constraints, the alternatives, or the risks. The questions arrive on the board like any other question, and the task you chose keeps running, because a brainstorm question does not pause it. The agent follows up on each answer and records a decision you reach in the task's history or the epic's document.

End the brainstorm with `agpj mode sparring`, and the agent goes back to listening. Questions about ordinary work are still accepted while you brainstorm. If the project goes to sleep, for example when a sleep window starts, the brainstorm ends and the agent stops asking. The commands are in [Brainstorm mode](../reference/cli#brainstorm-mode).

### When a card changes hands

When you give a card to another agent, the card stays in its lane and the history gets one entry that says which agent it was taken from and which it was given to. A card that was running goes back to waiting. The new agent is handed the card and the answers to the questions the previous agent left open, so you do not answer again or explain in the chat. Each session is shown only the work of its own agent, and the previous agent's session is refused if it still tries to change the card.

To give all the open cards of an epic to another agent at once, run `agpj epic assign <EPIC-ID> --agent <agent>` yourself in a terminal; add `--dry-run` first to see the list. Done and archived cards are left alone, and a card that changed meanwhile is skipped without stopping the rest. An agent cannot run this command, so ask it in the chat and it will tell you to run the command. See [Give an epic's cards to another agent](../reference/cli#epic-assign).

### Stop a run {#stop-a-run}

You can stop a run the board started. The agent is asked to stop what it is doing, and a run that does not leave within a few seconds is ended. The card goes to Paused, and its history gets one entry, "A person stopped the run." The agent's session stays saved, so the next note you send to the card resumes it from where it stopped. While the card is stopped, **Run now** does not start another run; send a note instead. Only you can stop a run from the board: an agent cannot stop its own or another agent's run. Stopping a card that is not running changes nothing.

## Wait for changes

```sh
agpj --project "My project" snapshot --json
agpj --project "My project" wait --after "<cursor>" --json
```

A cursor has the format `f1:<project-id>:<version>`. Use the value that `snapshot` returns; do not construct one.

- `wait` needs the server of the same data area. It starts one in the background when none runs, then listens for changes without polling.
- A server started in the background, by `wait`, a question that waits, or the hook, opens the project's board in your browser once, unless a board tab is already connected. See [Open the board in the browser](../reference/cli#open-the-board-in-the-browser) for when it does not, and for `agpj open`.
- It follows the same project through a rename, so update the name in future commands and hooks. Changes to other projects do not end it. If the project is deleted, it fails with `project_not_found`.
- `wait_timeout`, `board_unavailable`, `cursor_invalid`, and `project_not_found` are errors, never answers.
- When `wait` returns, read the full snapshot and history, reconsider the user's reason, then continue or ask a follow-up question.

## Listen for the next task

You can keep one already-open Codex or Claude Code session working through AI tasks in one project. Start listening explicitly (the command starts the server of the same data area if none runs) and choose how many seconds the board must have no eligible task before the command ends:

```sh
agpj --project "My project" wait --until task --idle-timeout 300 --json
```

The timeout is required and must be from 1 to 86,400 seconds; there is no default. A task already in Todo is returned immediately, so tasks created before listening are included. An AI task already in Doing is also eligible when its `agentStatus` is `idle` or `paused`.

Before starting or resuming the listener, inspect AI tasks by `agentStatus`: if any task is `running`, or has `awaitingAnswer` set while in Todo or Doing, resolve that work first (an AI task in Backlog or Done with an open question is left alone). A Running task that has had no history entry for 30 minutes is listed first in `nextTasks` as stalled; the agent continues it, or records why it cannot with `history add`. A Doing lane by itself does not block the listener.

Each successful call returns one task. Finish that task, then call `wait` again in the same session to take the next one. The selector follows the same order as the progress table: epics sorted by ID, each epic's saved waves and then task ID, followed by ungrouped tasks by ID. It selects only AI-owned Todo/Doing tasks with `agentStatus` of `idle` or `paused` that do not wait for an answer and are non-draft and non-archived.

It does not claim or edit the task. Read its epic's `EPIC.md` when it has one, its body, attachments, and current state before deciding whether its work is approved and ready to start. A task created with `agpj add` is the same kind of task, and the listener can pick it up later.

Use the listener procedure of the agent-project skill (printed by `agpj skills listening`) for the full loop, including decisions waiting for an answer and recovery after a session is interrupted.

When the task the session is working on in Todo or Doing is Awaiting answer, the session waits for that answer before taking another task, and the waiting time does not count toward idle timeout. An AI task in Backlog or Done with an open question is left alone, and the listener continues other work. When the answer is taken in, follow "After an answer" in `agpj skills waiting`: a Paused task in Doing goes back to Running by itself, and a task that a person paused or moved to another column keeps its current state. Only then does the session listen again.

An agent pauses a task in one case: when the reminder says a Running task has had no history entry for 30 minutes and the agent is not working on it, it runs `state <id> paused --actor ai --reason "<why>"`, and an agent that is working on it keeps going. When it is blocked on a person, it asks a question so that the task shows Awaiting answer; for any other cause it records why with `history add`. The same reminder asks the agent to write down what it has confirmed so far, or what blocks it, about every 30 minutes while the card is in progress; a note recorded earlier, a state change, or a hand-over restarts the 30 minutes. Only the agent the card is assigned to now is asked, and nothing is asked once the work ended, the card moved to Awaiting answer, or the agent changed. This also works for a session started with **Run now**, because the reminder arrives with the progress table after each tool call, not only when a turn ends; for Codex the plugin hooks must be trusted. The board never writes a progress note on the agent's behalf.

To keep a session on the board without typing the command, invoke the plugin's `wait` skill (`/agent-project:wait` in Claude Code). It follows the listener procedure with a 3600-second idle timeout when you give none, and starts the wait again after each `idle_timeout`, so the session stays attached until you interrupt it or an error stops it. It handles answers and requests before tasks.

`idle_timeout` is a normal exit with code 0. It says only that no eligible task appeared for the full requested interval. A lost server connection, invalid board data, deleted project, or invalid command is an error; it must not be reported as an empty board. See the [CLI reference](../reference/cli#wait-for-changes-or-a-task) for the output and error codes.

## Backlog and errors

A draft a person is writing (`draft: "human"`) is read-only for agents: `edit`, `mv`, `state`, and `history add` fail with `task_is_draft`. Work on other tasks until the user finalizes it.

A Backlog card is read-only for agents' moves: `mv` and `state` fail with `task_in_backlog`, while `edit` and `history add` work. An agent creates a Backlog card with `add --actor ai --backlog` only for a request for the plan; without `--backlog` its `add` creates an ordinary Todo task, also when it is for the user. A card reaches Todo only by a send (`mv <id> todo`, `epic send`), which a person makes, or an agent makes when you told it to. It never sends on its own judgment and cannot confirm a send with open questions (`human_only`).

On `AGPJ_ERROR`, a missing project, a technical connection failure, or an unreadable board, report the problem and stop board-dependent changes until a valid progress table is available. A timeout or an interrupted wait does not answer or expire a question. For causes and fixes, see [Troubleshooting](../operations/troubleshooting).

## Next

- [CLI reference](../reference/cli): every command an agent uses.
- [Decisions](./decisions): how agents ask, and how you answer.
