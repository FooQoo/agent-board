---
title: Working with agents
---

# Working with agents

Agent Board runs the agents, and you watch and step in. The board starts every run itself, you follow it on the board, and when something needs you, you step in from one place: the request screen, **Ask AI**. This page follows that flow in three parts: [start a run](#start-a-run), [watch it](#watch-a-run), and [step in](#step-in). Before that, it shows how to set up an agent. You can walk through the flow once in the [Quickstart](../quickstart), and the ideas behind it are in [The work model](../work-model).

```mermaid
flowchart LR
    S["Start<br/>Ask AI, Run now, Run epic"] --> W["Watch<br/>cards, run log, Messages"]
    W --> I["Step in<br/>note, answer, stop, resume"]
    I --> W
    W --> D["Done<br/>planned results delivered"]
```

- **Start.** You ask for work with **Ask AI**, or start a card with **Run now** or **Run epic**. The board launches the agent's session and gives it its connection to the board, so there is nothing to connect or to wait for.
- **Watch.** The card shows the state of the run, the **Execution log** shows what the agent does as it does it, and the **Messages** band shows what waits for you.
- **Step in.** You answer a question, send a note, stop the run, or resume it, and you can hand it to another agent. The board also resumes some stopped runs by itself.

## Set up your agents {#set-up-your-agents}

Run `agboard setup` once on your computer. It installs the **Agent Board plugin** for Claude Code, Codex, or both. The plugin holds the **Skill** (`agboard`, which tells the agent how to work) and the **Hook** (which hands the agent the progress table).

```sh
agboard setup
```

`setup` works in any folder and needs no project. On a terminal it goes like this:

1. **Agents.** It looks for `codex` and `claude` on your `PATH`. An agent it cannot find is named with the reason. When it finds both, choose **Codex**, **Claude Code**, or **Both** with the arrow keys and Enter. When it finds one, it uses that one.
2. **Plan.** It shows, for each agent, how the plugin will be installed or updated, every settings file it will change, whether the Codex hooks will be trusted, and any step you have to take yourself.
3. **Confirmation.** It asks **Apply these changes?** When Codex is in the plan, the question also says that the Agent Board hooks will be marked as trusted in Codex. Press `y` or Enter to go on. `n`, Esc, or Ctrl+C changes nothing.
4. **Remote access (optional).** After the plugin is installed, it asks whether to set up the remote connection for your phone now; the default is no. If you answer yes, it shows what is saved and asks whether the phone connects through ngrok or Tailscale. For ngrok it then asks for the fixed domain and the ngrok token, which you type hidden; for Tailscale it checks that Tailscale is ready and says what to do next if it is not. Each question can be skipped. This is the same step as [`agboard setup remote`](../reference/cli#save-the-remote-access-settings), which you can also run later.

After the run, start a new agent session to load the plugin. Then create or bind a project in your working folder (see [Install and start](../getting-started#create-or-bind-a-project)).

Without a terminal, or with `--json`, `setup` asks nothing. Name the agent with `--agent codex`, `--agent claude`, or `--agent all`, and add `--yes` to agree in advance or `--dry-run` to see the plan. `--dry-run` installs, creates, and changes nothing. The remote access step is skipped in these runs.

### What setup changes

- **The data folder.** It creates the data folder and its `shared` folder (see [Data and backups](../operations/data)).
- **The plugin.** It installs the plugin with the agent's own plugin command. The marketplace is the Agent Board repository at the tag of your `agboard` version, so the plugin always matches the command. Codex runs `codex plugin marketplace add https://github.com/FooQoo/agent-board.git --ref vX.Y.Z` and `codex plugin add agboard@agboard`. Claude Code runs `claude plugin marketplace add https://github.com/FooQoo/agent-board.git#vX.Y.Z` and `claude plugin install agboard@agboard`. When the plugin of this version is installed already, nothing is installed.
- **Access to the shared folder.** For Claude Code it adds the data folder to `permissions.additionalDirectories` in `~/.claude/settings.json`. For Codex it adds it to `sandbox_workspace_write.writable_roots` in `~/.codex/config.toml`. This works only with `sandbox_mode = "workspace-write"`. With any other mode, or a permission profile, setup leaves the file as it is and shows the step to take yourself; it never changes the sandbox mode. With `danger-full-access` nothing is needed, so nothing is written.
- **The agboard command in Codex.** It writes `~/.codex/rules/agboard.rules`, which lets Codex run `agboard` without asking each time: `prefix_rule(pattern=["agboard"], decision="allow")`. A file you already have is kept as it is. It is not written for `danger-full-access`.
- **Codex hook trust.** Codex runs a plugin's hook only after you trust it. With your consent, setup trusts the Agent Board hooks through Codex itself. Other hooks are not touched.

`CLAUDE_CONFIG_DIR` and `CODEX_HOME` move the Claude Code and Codex paths. Before it changes a settings file, setup copies it next to the original as `<name>.agboard-backup…`. It keeps your other settings and comments. If a settings file cannot be read, nothing is written and the file is named.

Exit codes: `0` for success, nothing to change, or a cancel; `1` when an agent failed or no agent could be set up; `2` for a bad command line, or when the needed options are missing without a terminal. An agent whose command is missing is skipped with the reason, and the other agent is still set up.

### Trust hooks

Writing the files does not mean the agent has loaded them. Start a new Claude Code session, or restart Codex, after setup. In Claude Code, review the Hook with `/hooks`. In Codex, setup has trusted the Agent Board hooks when you agreed; you can review them with `/hooks`.

### Update the plugin {#update-the-plugin}

After `brew upgrade fooqoo/tap/agboard`, the plugin updates itself. When a new agent session starts, the Hook compares the plugin the agent runs with the one your `agboard` ships. If they differ, it reinstalls the plugin from the tag of your `agboard` version in the background, and the agent tells you so; the new plugin applies from the next session. Nothing is asked. For Codex, the update also marks the Agent Board hooks as trusted, but only when the hook definition it installed is exactly the one your `agboard` ships; your consent in `agboard setup` covers trusting Agent Board's own hook. A changed or unknown definition is never trusted. This is the same reinstall that `agboard update` does, so you can also run it yourself, which is needed in these cases:

- **Codex, when the hook definition is not the one `agboard` ships.** Codex runs a plugin's hooks only after they are trusted, and the trust is tied to the hook definition. The definition rarely changes, and the automatic update trusts only the definition `agboard` ships. If the installed one differs, nothing is trusted and the agent tells you: run `agboard update` once (it asks the same question as `setup`).
- **The automatic update could not finish.** The agent then tells you that it did not complete (for example, no network to GitHub). The update is not tried again for six hours; run `agboard update` to try now.
- **The plugin is broken or was changed by hand.** `agboard update` always reinstalls it.

To turn the automatic update off, set `AGBOARD_NO_PLUGIN_AUTO_UPDATE=1` in the environment of the agent.

```sh
agboard update
agboard update --yes
```

`update` handles every agent that has the plugin; `--agent` limits it to one. It moves the marketplace to the tag of the new version, installs the new plugin, and trusts the new Codex hooks again. It shows the plan and asks the same way `setup` does; `--yes` answers in advance and `--dry-run` shows the plan only. It changes no settings file. An agent without the plugin is skipped with a note to run `agboard setup`.

### What the hook does

- **Folder resolution.** The hook command is fixed, `agboard hook --agent claude`, with no project name or session ID. It reads `cwd` from its input and uses the nearest registered ancestor folder; an explicit `--project NAME` overrides the binding. A folder with no binding at all is not an error: the hook prints nothing and exits normally, so the Hook does not disturb work in other folders. A broken binding, a bound project that was deleted, or an unreadable `cwd` returns `AGBOARD_ERROR`; the hook never guesses another project.
- **When it adds context.** At the start of a session the hook adds the progress table and the working rules. While the agent works, it adds the table again only when the board changed since the last one it gave that session, or when a new reminder appeared; otherwise it adds nothing. In a session started with **Run now**, the table lists only the card the session works on (or, for an epic's run, the cards of that epic), and a change to another card does not add it again. A session you start with **Run now** gets the table at its start like any other, and its first message adds the task and the short rules: the card is already in Doing and Running, so the agent does not start it again and works on that card only; write only to your own cards, record progress with `agboard history add` about every 30 minutes, and ask with `agboard message ask`. A note you send to a running card also arrives through the hook when it cannot be typed into the live session (see [Notes](#notes)).
- **Progress table.** The hook supplies the same concise table as `agboard progress`. Done, archived, and Awaiting answer tasks are left out unless you add `--include-awaiting-answer` or `--include-done COUNT` to the hook command (see [Epics and progress](../watch/epics)). If the table exceeds 256 KiB or cannot be read, the agent gets `AGBOARD_ERROR` and must not make board-dependent changes.
- **Turn-end checklist.** When an agent ends a turn, the hook checks a short list of rules and, if any gives an item, returns a checklist once before the agent stops. Items under `Found` (`NG:`) are confirmed by the hook; items under `Check` (`[ ]`) are triggered by the turn and the agent decides whether they apply. The rules cover a question that was put only in the chat instead of on the board, and a result that was not recorded (the turn opened a pull request, pushed, or wrote an image while a task was running, or a finished task has no final result). It reminds at most once per turn, and does nothing in a folder with no project. In a session started with **Run now**, it never asks the agent to start or pick up a task, or to review the board, because that session works on its own card only. Codex needs this hook trusted: run `agboard update` after upgrading.

### What agents may edit

- Agents may edit only a non-draft task's `TASK.md` and an epic's `EPIC.md`, as the project's `README.md` allows.
- A task's metadata is stored in the board's database and is changed through the CLI. `TASK.md` holds the body, the acceptance conditions, and the history.
- Task operations add history automatically; a decision that changes state goes in the `--reason` of the move or state change, and one that does not but matters later is added once with `history add`. Plans and concise verification results in the body.
- Agents never write an epic's state, never touch the board's database, never delete task or epic folders, and never put machine-specific absolute paths in shared files.

The format is in [Markdown file format](../reference/file-format).

Agents write history in the language saved in the settings, and in the task body's language when none is saved. Generated notes, from the browser, the CLI, and automatic completion alike, use the language saved in the settings; a change applies to the next note. Only when no language has been saved do browser operations use the screen language, and CLI operations and automatic completion use Japanese when the body contains Japanese characters, otherwise English; empty bodies and the default template use the title. Existing history and reasons you entered stay unchanged.

## Register agents: tool, roles, and limit {#choose-the-tool}

Open **Settings** and choose **Manage** in the **Agents** row. The **Agents** dialog shows one row for each agent: its name, and under it chips for its tool, its role, the number of sessions it may run at once, and whether a session is using it (**In use**) or it is **Waiting**, the same words as the run states. **Edit** on a row opens the form for that agent. Below the agents, **Orchestrators** only says whether a chat is **Connected** to manage the board (see [Manage the board from a chat](#orchestrator)); while one is, **Revoke** ends the connection. The dialog shows no contact details, and no line about the terms of a provider: those are yours to settle with the provider.

1. To set or change the tool of an agent, choose **Edit** on its row, choose **Codex** or **Claude Code** under **Tool**, and choose **Save**. An agent that has no tool shows **No tool** until you choose one. The tool runs the tasks given to that agent; a task whose agent has no tool cannot be run, and **Run now** is hidden for it.
2. To register another agent, choose **Add agent**, enter a name, the tool, and the role, then choose **Save**. The tool can stay **No tool** and the role **None**.
3. To limit an agent, set **Concurrent sessions** in **Edit** to a whole number of at least 1. The default is 3.

The number you enter applies to plans and to runs separately. With 3, the agent can run 3 plans and 3 runs at once; the row's chip says so (**Up to 3 plans and 3 runs at once**).

- **Plans** are the planning sessions that **Ask AI** starts for a request with no card, both when they start and when your answer resumes them.
- **Runs** are everything else the board starts: **Run now**, **Run epic**, resumes, and the planning agent that revises a card for a note.

The limit belongs to each agent, and there is no limit across agents. When one kind is full, the next of that kind waits, and the run log shows the agent's name and limit; it starts by itself when one of that kind ends, is stopped, fails to start, or, for a plan, ends at its questions. The other kind, and other agents, start within their own limits meanwhile. The board sets no limit on how many worktrees exist.

### Choose roles {#choose-roles}

An agent can have two roles. An agent with the planning role can plan your requests, and an agent with the execution role can carry out cards.

- **Role.** Choose **Edit** on an agent, choose **None**, **Planning**, **Execution**, or **Planning and execution** under **Role**, and choose **Save**. An agent with no role is never picked automatically; it works only on cards you give it.
- **Which agent is used.** When a card or request does not name an agent, the board uses the first agent, in the order they were registered (A-1, A-2, and so on), that has the needed role: a new AI card goes to the first agent with the execution role, and a request that names no card is planned by the first agent with the planning role. Nothing else is saved, so if you take a role away from an agent or delete it, the next pick moves to the next agent that has the role. If no agent has the role, the board says so and asks you to give one in settings.
- **For one request.** In **Ask AI** you can choose another agent for one request; it plans the request and takes the cards the plan makes (see [Editing and image attachments](../watch/editing)).
- **The first agent.** If the project has no agent yet, the first AI card you create also creates one, with both roles. If agents exist but none has the execution role, the card is created with no agent, and starting it fails until you give an agent that role.
- **Epics.** An epic has no agent of its own. Its cards share one (see [When a card changes hands](#when-a-card-changes-hands)).

`agboard agent ls` shows the roles and the tool of each agent.

## Start a run {#start-a-run}

The board starts every run. You never open a session yourself and connect it to the board. There are three ways to start:

- **Ask AI with no card.** The request starts a planning session that asks its questions and puts an epic and its tasks in the Backlog (see [Ask AI](../watch/editing#ask-ai)).
- **Run now** on a card, to carry out that card.
- **Run epic** on a card of an epic, to carry out the whole epic.

When the board launches the agent, it gives the session its connection to the board by itself. The session can write the cards of its own agent and no others, and the connection ends when the run ends. A card in Todo moves to Doing and shows Running, with one history entry saying that the board started the agent; a card already in Doing goes to Running. This happens when the agent is launched, not while the run is queued, so a queued card stays in Todo. A card the board cannot change, such as a draft or a card that waits for an answer, keeps its state, and the run still starts. Sending a card from the Backlog to Todo does not start it, and neither does moving a card.

A run started this way can run `agboard`, the build and test tools, and local commits without asking, and nothing else; see [Sessions the board starts](../../dev/concepts/security.md#sessions-the-board-starts). The board runs Claude Code and Codex through its own adapters for the Agent Client Protocol (ACP), the single path every run uses. Over this path an agent can search and read the repository with commands like `rg`, `grep`, `cat` and `git log`.

A session you open yourself in a terminal is not connected to the board. It reads the progress table through the hook, but it cannot change the AI cards that are in Doing or Done. To manage the board from such a chat, approve it as an orchestrator (see [Manage the board from a chat](#orchestrator)). To put the outcome of its work on a card, ask it in one sentence (see [Return work from an ordinary chat](#return-from-chat)).

### The run button of a card

The button sits beside the card's agent in the task details, on a PC and on a phone. Right after the details open it reads **Loading…** and cannot be pressed, at the same size as the button that replaces it, so the header does not move. Then it becomes one of these:

- **Run now**, on a card outside an epic, or of the `BUG` or `ENHANCEMENT` epic, that has never run. Pressing it once starts the card's agent and opens the card's run log. When every session of the agent is in use, the log shows the run as queued. While the start is on its way, the button swaps its icon for a spinner while keeping its label and cannot be pressed again, so it starts one run. When the run cannot start, the spinner clears, the reason appears beside the button (under it on a phone), and you can press it again.
- **Execution log**, on a card that is queued, running, or has run before, and also when the board could not read the card's run. It opens the log, where you run the card again, resume it, or stop it; those buttons also swap their icon for a spinner while waiting for a response and block repeat presses. When a run ends, a line beside the button says how: for example that it stopped waiting for approval and which tool was denied, that it exited with an error status, or that it exited normally without finishing the task.
- **Run epic**, on a card of an epic that has never run, other than `BUG` and `ENHANCEMENT`; see [Run an epic](../watch/epics#start-from-a-card). It appears only after the board has read the epic's current run, so it never shows for a moment on an epic that is already running. While the start waits for a response, its icon turns into a spinner while keeping its label and blocking repeat presses.

### An epic runs in one session {#epic-session}

An epic is one piece of work with one session: the whole epic is worked on one branch, in one worktree, by one agent. The agent is given the plan (the cards, their acceptance conditions, their planned results, and their order) and where the run stands, and it chooses how to work. Stopping and resuming work on the epic, not on one card, and the log is one log for the whole epic. See [Run an epic](../watch/epics#run-in-order).

### Break a request into tasks {#break-a-request-into-tasks}

When you ask an agent for work that is more than one task, it decides what you asked for. If you ask for the plan only, it puts a plan in the Backlog: an epic with its goal, scope, and completion conditions, and the tasks in the order they will be done. Backlog cards mean "do not start", so nothing starts until you send them to Todo (see [Backlog and errors](#backlog-and-errors)). If you ask it to carry out the work, it creates ordinary Todo tasks and goes on once its questions are answered, without asking you to approve a start; only tasks that are ready in Todo are handed to the agent. If it is unclear whether you want the plan only or the work done, it asks you with a question before it makes the plan. Questions on a Backlog card are answered and the plan is revised in the chat, but the work on it is not handed out until you send it to Todo.

1. **Questions about the plan.** The agent asks what it cannot settle itself, as ordinary questions with choices and a recommendation. A task that refers to an open question shows **Awaiting answer** until you answer. A planning session ends at its questions and frees its slot; your answer resumes it (see [The planning log of a request](./decisions#planning-log)).
2. **Revisions.** The agent changes the epic and the tasks as your answers say, and asks more questions if something is still open.
3. **Send.** A Backlog plan starts only when you say so. Tell the agent in the chat ("start it"), and it sends the plan with `agboard epic send <EPIC-ID> --actor ai` or `agboard mv <id> todo --actor ai`, recording in the reason that you told it to. The agent never sends on its own judgment, even when the plan looks ready. You can also send it yourself, from the board or with `--actor human`. If a question on one of the tasks is still open, the send is refused (`send_with_open_questions`) until you confirm it with `--force`; an agent cannot confirm it (`human_only`). The history records "A person sent the task to Todo." or "An agent sent the task to Todo." with the agent's reason.
4. **Work.** After the send, you start the work with **Run now** or **Run epic**, and the agent works through the tasks in the epic's order without asking each time.

After the start, the agent calls you only when:

- your intent is unclear and the reading changes the result;
- your preference decides it, such as the look, the wording, or what comes first;
- an action cannot be undone, such as deleting, publishing, or sending something outside;
- the work turns out bigger than you asked for.

It decides everything else itself and records each decision in the task's history. While it waits for you, it can still work on parts that do not depend on the answer. A task you put on the board yourself is not a draft and needs no start.

## Watch a run {#watch-a-run}

### The state on the card

A card the board runs shows the state of its run: **Idle**, **Running**, or **Paused**, with a short reason beside it when there is one, and **Awaiting answer** over any of them while the card waits for an answer. Moving a card or sending it to Todo does not start a run. When the run ends the card goes to Paused and stays in Doing. An epic's cards follow the epic's run: the cards the session has taken up are the ones in Doing (see [Run an epic](../watch/epics#run-in-order)).

### The execution log {#execution-log}

**Execution log** in the task details opens the conversation of the run as it happens: what the agent says, the tools it calls and their results, and the notes you sent. The log is streamed, so it follows new output, picks up again after a lost connection, and cuts long tool output behind **Show all**. Closing the log does not stop the run, and you can reopen it at any time.

A card that has run more than once shows its runs one after another; **Load earlier runs** reads the older ones. The bar under the log is where you step in (see [Step in](#step-in)). When the run is over, a line says how it ended.

A note you send from the log shows at once as one bubble marked **Sending**. The same bubble then changes to the state the note reached, such as **Delivered live** or **Queued** (see [Notes](#notes)), whether the log, the board's answer, or the card's note list reports it first, and it never goes back to **Sending**. Two notes with the same text stay two bubbles, each with its own state and pictures. When a note is not sent, or is saved but cannot be handed to the agent now, its bubble says why and offers **Retry** and **Discard**; a retry keeps the same bubble.

A completed card keeps the **Execution log** button when the card or its epic has a recorded run, and hides it when none exists. Opening the log from a completed card shows it read-only: you can read the conversation and follow any new output, without the message field or the run, stop, and resume controls. The log of a request's planning session is the same log (see [The planning log of a request](./decisions#planning-log)).

### Why a run stopped {#why-a-run-stopped}

When a run is not going, the card's state says why, and the bar under the run log says it in a sentence.

| What the card shows | Meaning |
| --- | --- |
| **Waiting to start**, **Waiting for a free slot**, **Waiting for the workspace** | The run was accepted and waits to start, for a free session of its agent, or for its worktree to be released. |
| **Stalled** | The run is alive but recorded nothing for 30 minutes: no history entry, edit, commit, or progress on a condition. |
| **Awaiting answer** | The session waits for your answer. |
| **Stopped, can resume** | You stopped the run. A note or **Resume** continues it. |
| **Retry at** a time | The start failed and the board tries again at that time. |
| **Limit until** a time | The agent reached its usage limit and the run waits for the limit to end. |
| **Sign-in required** | The agent's own tool needs to be signed in; only you can do that. |
| **Failed** | The run failed and no retry is left. |
| **Ended, conditions unmet** | The run ended, but the card's acceptance conditions are not all met. |
| **Denied:** an operation | The run stopped after the board denied an operation (see below). |

When the board denies one of an agent's operations, it refuses that operation only:

- **The denied operation does not run.** The run itself goes on, on a card and in an epic run alike.
- **The agent is told why.** It also learns which commands it may use instead, and carries on with the allowed work in the same session. If it stops at the denial, the board sends it one more message in the same session that names the denied operation and asks it to go on. It does this after each new denial, up to five times in a run.
- **You can read the reason in the run log.** Each denied operation is a warning line there, with the reason, and each message to the agent is a line too.

When the work cannot be done without the denied operation, the agent asks you on the board, or records in the card's history what is left undone and why. The card is not counted as done. If the run ends without a commit or a progress record, it is not counted as finished either: the run log and the card's history name the denied operation and the reason, and you can run the card again from its run log.

If the board server restarts while a run is going, it finds the agent process it left behind, stops it, and resumes the run's saved session, so a restart does not start the card over.

### When a card is done {#when-a-card-is-done}

A card is done when the results it planned have been delivered.

- **A plan before the work.** An AI card has at least one acceptance condition, which describes the finished behavior (never tests or CI), and at least one planned result, which says what the card will deliver, such as a report of what was made or a merged pull request when the work needs one. Without a condition, the board refuses to send an AI card to Todo or move it to Doing, and says to add one; a card in the Backlog can be saved without. If you leave out the planned results, the board adds one final result, "A report of what was made (1 to 3 lines)". A card that is yours needs neither.
- **Delivering.** The agent registers each planned result when it reaches its condition. When it has verified the conditions, it registers the final result, a report of one to three lines in your words. The card moves to Done by itself once the final result is recorded and every planned result has arrived, as long as the server is running.
- **Conditions unmet.** If a condition is still unmet when the agent tries to finish, the board holds the result and asks you what to do (see [A final result held for unmet conditions](./decisions#held-final-result)).
- **Pull requests.** Each card is sized to one pull request, and when the agent is unsure it plans one pull request for the whole epic in the last card. The board does not check whether a pull request was merged: when a planned result says merged, the agent checks before it registers the result.
- **After the fact.** A result counts when it is registered, and you do not accept it. You read it afterwards, and if you disagree, you send a note or a question back to the card.
- **Epics.** An epic has no planned results. It is complete when every card of it is Done or archived (see [Epics and progress](../watch/epics)).

After reading an editable AI task, the agent shortens an unclear title to describe the affected area and requested change before starting work. The original request and images stay in the task body and attachments. An already clear title stays as it is. Completed tasks are not renamed by the agent.

### Questions and notices {#questions}

An agent tells you two kinds of things on the board.

| | Question (decision) | Notice |
| --- | --- | --- |
| What it is | A decision the agent cannot make. | Something the agent decided and kept going on. |
| Does work wait? | Yes. The card shows **Awaiting answer** until you answer. | No. Nothing waits and nothing stops. |
| How it is asked | `message ask`, which waits for the answer. | `message ask --no-wait`. |
| What you do | Answer. | Leave it (**Got it**), ask the agent to redo it (**Redo**), or stop the card's run (**Stop**). The board closes a notice you ignore after 7 days. |

See [Decisions](./decisions) and [Notices](./decisions#notices) for how you answer.

Every question an agent asks is on the board, with choices, so that the record stays in one place. While you are talking with the agent, it also writes the same question in the chat as plain text, with its choices and its recommendation, and says that the question is on the board. Answer wherever is easier:

- **In the chat.** Reply in your own words. The agent records them on the board as your answer with `message answer --via chat` and continues. It never answers a question itself.
- **On the board or your phone.** See [Decisions](./decisions).

Whichever answer is recorded first is the one that counts, and the agent does not ask the same question again in the other place. If you answer on the board and then differently in the chat, the agent tells you which answer was recorded and continues with it.

The agent keeps `message ask` running until every question is answered, up to 10 minutes at a time, and after a timeout waits again for the same questions. When nobody is in the conversation, such as during a long unattended run, the agent asks only on the board. A question that is open when the agent has gone away is not lost: it stays on the board until you answer it or the agent withdraws it.

The agent writes its chat replies in the language you use with it. Everything it puts on the board follows the language you chose in the board's settings, English or Japanese: card titles and bodies, acceptance conditions, epics, questions and choices, history reasons, and results. This holds whatever language your request or the tool output was in. After you change the setting, the next thing the agent writes uses the new language. If the agent writes in the other language, the command is refused with `content_language_mismatch`, nothing is saved, and the agent rewrites the text and tries again. Quotes, names, code, and identifiers stay as they are, and text you wrote yourself or that is already saved is never checked. When no language is saved, the agent follows the language you use with it.

### Sleep mode {#sleep-mode}

For daily sleep, set a [sleep schedule](../watch/board#mode) on the board.

When you go away on purpose, switch the project to sleep mode (`agboard mode sleep`). In sleep mode the agent does not bother you: the questions it would ask are decided by a subagent. The agent holds a question only when it truly needs you. A held question is not shown on the board, not notified, and not sent to the chat, and the task it belongs to does not wait for it. The board shows how many questions are held in the **Sleep** indicator. When sleep ends, whether you switch the mode or the daily window ends, all held questions reach you at once, in the order they were held, and behave like ordinary questions. The agent can withdraw a held question it no longer needs, and a withdrawn one is never delivered. The agent has a subagent decide, based on the existing code, the project's docs, and the answers you gave to earlier questions, and then continues with the conclusion without waiting. Work that only you can do, such as a check on a real device, is left undone; the agent notes in the task history that you need to complete it and why, and moves on to other work.

An urgent question (`message ask --urgent --reason`) is the one exception: it is not held. It reaches you at once with an **Urgent** mark and the reason, and the agent uses it only before an irreversible action, before an action with external effects, or when its work is truly blocked.

When you come back, the task's history shows each decision: what the question was, what was chosen, who decided (`subagent:NAME`), why, and what it rests on (code, documents, or past questions such as `Q-12`). If you disagree, tell the agent and it changes course. `agboard mode sparring` returns to the default, where the agent asks you again. The commands are in [Sleep mode](../reference/cli#sleep-mode).

### When a card waits for an answer {#awaiting-answer}

When a task the agent is working on in Todo or Doing is Awaiting answer, the agent waits for that answer before it continues that task, and goes on with other work in the meantime. An AI task in Backlog or Done with an open question is left alone. When the answer is taken in, a Paused task in Doing goes back to Running by itself, and a task that a person paused or moved to another column keeps its current state.

### Pausing and progress notes {#pausing-and-progress-notes}

An agent pauses a task in one case: when the reminder says a Running task has had no history entry for 30 minutes and the agent is not working on it. When it is blocked on a person, it asks a question so that the task shows Awaiting answer; for any other cause it records why with `history add`. The same reminder asks the agent to write down what it has confirmed so far, or what blocks it, about every 30 minutes while the card is in progress; a note recorded earlier, a state change, or a hand-over restarts the 30 minutes. Only the agent the card is assigned to now is asked, and nothing is asked once the work ended, the card moved to Awaiting answer, or the agent changed. This also works for a session started with **Run now**, because the reminder arrives with the progress table after each tool call, not only when a turn ends; for Codex the plugin hooks must be trusted. The board never writes a progress note on the agent's behalf.

## Step in {#step-in}

You step in from the request screen, **Ask AI**. Choose the card the request is for, and the board handles it by the card's state:

| Card | What the board does with what you write |
| --- | --- |
| None | Starts a planning session. |
| Backlog or Todo | Saves it as a note on the card and starts the planning agent, which revises the card to follow it: its title, body, acceptance conditions, and planned results. The card's own agent is not started, and the card stays in its lane. A Todo card that has already run is treated like a stopped card in Doing. |
| Doing, Running | Delivers it to the running session. |
| Doing, Paused or Idle | Resumes the saved session with your note, or starts the card's agent with it when there is no saved session. A card of a planned epic keeps the note for the epic's run instead, unless you had it run alone (see [Start from a card](../watch/epics#start-from-a-card)). |
| Doing, Awaiting answer | Records it as the answer to the open question, or withdraws the question and keeps your text as a note. |

The board starts the agent by itself and asks you nothing. The card's history says what it did, and the card's run log shows the run, including the planning agent's run. When the board cannot start an agent, for example because the card waits for an earlier card of its epic or no agent has the planning role, it keeps the note on the card, and both the note in the run log and the card's history say why.

A card in Done cannot be chosen. The whole screen, with its toolbar, pictures, and the choice between planning only and going on to implementation, is in [Ask AI](../watch/editing#ask-ai).

### Notes {#notes}

A request you send to a card is a **note**. The card keeps every note sent to it in its own inbox, with a delivery state, so you can see whether the agent has it. A note is delivered one of these ways, and the request shows which one:

- **Delivered live.** The session takes messages while it works, so the note is typed into it at once, in the turn it is running or as the next one.
- **Delivered at its next step.** The session does not take live messages, so the hook shows the note to the agent after its next tool call.
- **Delivered on resume.** The card was stopped with a saved session, so the session is resumed with the note as its first message.
- **Delivered with the first instruction.** The note is added to the first instruction of a new session of the card's agent: one the note started, or the card's next start.
- **Delivered to the planning agent.** The card had not run yet, so the planning agent took the note and revised the card.
- **Seen by the agent.** The agent acknowledged the note on the card (`message ack`), which also writes one line in the card's history.

A card that is Done or archived takes no note, except that a Done card whose session is still running does. See [Requests](./decisions#requests).

### Stop a run {#stop-a-run}

You can stop a run the board started: choose **Stop the run** in the run log, or **Stop the run** in **Ask AI** for a running card. The agent is asked to stop what it is doing, and a run that does not leave within a few seconds is ended. The card goes to Paused, and its history gets one entry, "A person stopped the run." The agent's session stays saved, so the next note you send to the card resumes it from where it stopped. While the card is stopped, **Run now** does not start another run; send a note instead, or use **Resume**. Only you can stop a run from the board: an agent cannot stop its own or another agent's run. Stopping a card that is not running changes nothing.

### What protects a run on each system {#protections}

The protections of a run depend on the system the board runs on. The first line of the run log says which one applies, and why when the OS sandbox is not used, so a run never goes without protection unannounced.

| System | Claude Code | Codex | Stopping a run |
| --- | --- | --- | --- |
| macOS | Runs inside Claude Code's OS sandbox (Seatbelt, `sandbox-exec`). | The board asks Codex for its `workspace-write` sandbox (`read-only` for planning). | The board signals the run's process group. |
| Linux | Runs inside the OS sandbox (bubblewrap, `bwrap`; install it when the log says it is missing). | The same as on macOS. | The board signals the run's process group. |
| Windows | Claude Code has no OS sandbox that the board can use here, so the run is held to the allow-list instead. The log says "without the OS sandbox (the platform has no supported sandbox)". | The board cannot confirm that Codex runs in a sandbox on Windows, so it holds the run to the allow-list too and says so in the log. | The run, and every process it started, is put in a job object, and the stop ends the whole job. |

Inside an OS sandbox, a session may write only to the card's worktree, the data folder, the repository's git folder, the temporary folder, and the tool caches, and reaches only a short list of hosts and the board. Every command that no deny rule matches runs without a question. Without it (the allow-list), only single commands from the allow-list and read-only commands run; chains, pipes, loops, and substitutions are denied, and the reason names the missing sandbox. `"sandbox": "off"` in `agent-policy.json` has the same effect on any system. An agent that is not Claude Code or Codex (a provider you registered) always runs on the allow-list.

On Windows, a stop first asks the run to leave and, when it stays for a few seconds, ends its job: the agent, its tools, and a tool whose parent has already exited all end, and the card's slot is free for the next run at once. A run that ends by itself with an error frees its slot the same way. The job does not end when the server stops, so a run keeps going across a restart, as it does on macOS and Linux.

A project's worktree setup command runs with `sh -c` on macOS and Linux and with `cmd /C` on Windows, so write it for the shell of the system.

### Resume a stopped run with another agent {#resume-with-another-agent}

When a run has stopped, the bar under its log shows why it stopped and offers **Resume** with a choice of agent. The choice is the same agent chip as in **Ask AI**: it shows the agent and its tool, and pressing it opens a drawer of the agents (a dialog on a PC, a bottom sheet on a phone). As in **Ask AI**, the chip sits on the left and the button on the right of the same row, on a PC, a tablet, and a phone; the **Run** button of a card that has never run has the same chip beside it. On a narrow screen the chip cuts a long agent name and leaves out the tool, so the button keeps its whole label. When only one agent can run cards, there is no chip and the button takes the whole row. It starts on the agent the card runs with now, and **Resume** continues its saved session, which is cheap and keeps what the agent already knows.

Choose another agent and the button reads **Change agent and resume**. Another agent cannot take over a saved session, so it starts a new session in the same worktree and on the same branch, and its first message carries what the earlier runs did: the state of the worktree, the recent history of the card, and a summary of the run logs, with secrets hidden. Commits already made stay. The card is given to the new agent, as when you change its agent in the card. This bar, on a phone too, is the one place for it.

So that a resumed run does not stop at the same place again, the board puts a short note before its first message, and adds one line to the card's history that says the same:

- **An operation was denied.** The note names the denied operations and lists what the session may run.
- **The run ended with acceptance conditions unmet.** The note lists the conditions that are not met.
- **The run recorded nothing for a while.** The note asks the agent to report its progress first.

The board starts a new session with the run logs by itself when it cannot resume the saved one, and one history entry says why.

### Automatic recovery and hand-over {#automatic-recovery}

The board resumes some stopped runs by itself, within bounds, so that a small trouble does not wait for you. Each one is a single line in the card's history, and it never notifies you.

| The run stopped because | The board does | How many times |
| --- | --- | --- |
| It failed, or the start failed after its own retries | Resumes the saved session with the same agent. | 3 |
| It recorded nothing for the stall time | Stops it and resumes the saved session with the same agent, asking it to report progress. | 2 |
| An operation was denied | Resumes with the same agent and tells it what is allowed. | 1 |
| It ended with acceptance conditions unmet | Resumes with the same agent and names the conditions. | 1 |
| The agent reached its usage limit, or needs to be signed in | Hands the card to another live agent that has the execution role and a tool whose provider differs from the one that stopped, whose provider is not at a usage limit itself, and that the card has not already left, in ID order. It works in the same worktree and branch, with the run logs in its first message. | 2 hand-overs |

A usage limit with no other agent to take the card is waited out; the run continues when the limit ends. No other stop ever changes the agent. A retry waits longer each time (30 seconds, then 60, then 120), and the counts start again when the card makes progress, meaning an acceptance condition is met or a result is delivered. Counts older than six hours are forgotten. `AGBOARD_RECOVERY_DELAY_SECS` sets the first wait. A card of an epic is left to the epic's own run, which is recovered the same way: the same bounds, the same hand-over to another agent (in the epic's worktree and branch), and a question about the epic when the board gives up. The hand-over line is written in the history of the epic's first open card.

Three limits keep the recovery from running away. It looks only at a stop that happened while the server was running and is not older than two hours (`AGBOARD_RECOVERY_WINDOW_MINUTES` changes it; a stalled run has no age limit), so installing a new version does not wake every old stop at once. A card gets at most eight automatic recoveries in 24 hours, however much progress it makes. And you can turn all of it off, retries and hand-overs alike, with `"autoRecovery": false` in `agent-policy.json` in the data area, or with `AGBOARD_AUTO_RECOVERY=0`. A hand-over waits 30 seconds first (`AGBOARD_RECOVERY_SWITCH_DELAY_SECS`).

When the bounds are used up, or only a person can go on (an agent needs to be signed in and no other agent can take over), the board raises a question for the card, in plain words and in the board's language: "Card #12 (title) cannot move on by itself: the agent reached its usage limit, and no other agent can take the card over." Its choices are the actions: **Resume with** the same agent, **Resume with** another agent (one choice for each agent that can run cards), or **Stop here**. Choosing one makes the board do it, once. The board asks once for each stop: while it carries out your answer, even when that takes a moment, it raises no second question about the same stop. If the resumed run stops again and needs you, a new question comes. The question is a decision like any other: it is notified, it is held while sleep mode is on, and it closes when you answer. After **Stop here**, nothing resumes the run again.

### When a card changes hands {#when-a-card-changes-hands}

When you give a card to another agent, the card stays in its lane and the history gets one entry that says which agent it was taken from and which it was given to. While the board runs the card and it shows Running, its agent does not change: the board tells you the card is running, and you stop the run first. A card that an agent you started yourself reported Running goes back to waiting. The new agent is handed the card and the answers to the questions the previous agent left open, so you do not answer again or explain in the chat. Each session is shown only the work of its own agent, and the previous agent's session is refused if it still tries to change the card.

The cards of an epic share one agent, because one session runs the whole epic. When you change the agent of a card of an epic that is not done, every AI card of the epic that is not done or archived gets the same agent in the same change. Each card that followed gets one history entry: "A card of the epic changed its agent, so the agent is now (agent name)." Done and archived cards and your own cards keep their agent. While a card of the epic is running, nothing changes, and the board tells you which card is running; stop that run first. A card outside an epic changes alone.

To give all the open cards of an epic to another agent at once, run `agboard epic assign <EPIC-ID> --agent <agent>` yourself in a terminal; add `--dry-run` first to see the list. Done and archived cards are left alone, and a card the board is running, or one that changed meanwhile, is skipped without stopping the rest. An agent cannot run this command, so ask it in the chat and it will tell you to run the command. See [Give an epic's cards to another agent](../reference/cli#epic-assign).

### Manage the board from a chat {#orchestrator}

A chat you opened yourself in a terminal, in Claude Code or Codex, can manage the board once you approve it. This is for working from your phone: you ask the chat in your own words to move a card, run it, stop it, or reassign it, and the board does it.

1. In the chat, run the `orchestrate` skill (`/orchestrate` in Claude Code, `$orchestrate` in Codex). It asks the board for approval and gives you a match code.
2. The board shows an approval request in **Messages**, with the tool, the folder, the session, and the same match code, on the PC and on your phone, The request is an urgent question, so sleep mode does not hold it. Choose **Approve** only when you started that chat yourself; choose **Deny** otherwise. The request lasts 10 minutes. A chat that the board started cannot become an orchestrator, and an agent cannot approve one.
3. Once approved, the chat can use the board's commands as the screen does, plus `orchestrate run`, `run-epic`, `stop`, `rm`, `assign`, and `send`. It never changes settings, notifications, remote access, sleep mode, or the registered agents. The history marks what it does as **orchestrator**. A card of a planned epic runs in the epic's run, which the chat starts as **Run epic** does when you ask it to run the epic; it runs such a card alone only when you explicitly ask it to run that card alone (see [Manage the board from a chat](../reference/cli#orchestrate)).
4. The approved chat asks its own questions in the chat, not on the board: Claude Code shows them with its choice question, and Codex, which has none, writes the choices in its reply. Answer them in the chat. The questions of the cards' agents still come to **Messages** on the board, and you answer them there.

The connection ends when the chat ends, when you choose **Revoke** next to it under **Settings → Agents → Orchestrators**, or when it has shown no activity for 12 hours. A chat you resume has to be approved again.

### Return work from an ordinary chat {#return-from-chat}

When a fix cannot wait for the board, ask an agent for it directly in an ordinary chat. Once it is done, one sentence puts the outcome on the card it belongs to, and the chat goes on as before.

1. Work in the chat as usual. Nothing needs to be switched on first, and the board is not involved.
2. Ask in your own words, for example "return this to #42" or "この結果を #42 に戻して". The agent picks the `return` skill from that sentence. If it does not, call the skill by name: `/return` in Claude Code, `$return` in Codex.
3. The agent saves one report on card #42: what was changed, what it actually checked in the chat, and the link of the pull request when there is one. It asks you first only when the card, the part of the work, or the request itself is unclear, and it asks in the chat. If you cancel there, or answer with something else, nothing is saved.
4. It answers with the card's number and title and what was saved. When you asked it to finish the card and the card cannot complete yet (a condition is unmet, a run or a question is in progress, or nothing was checked), it says so, and the report stays a report.

After that the chat is an ordinary chat again: the next fix you ask for is not reported unless you ask again. A card number you mention in passing, such as "the same bug as #42", saves nothing.

A card that an agent is working on (an AI card in Doing) is protected. For such a card the chat asks you to approve that one report on the board, with a match code, and waits; nothing is written until you choose **Approve** (see [A protected task](../reference/cli#return-approval)). If you move on to other work while it waits, the chat drops the report and does not send it later.

How this differs from the other ways to work with an agent:

| | Ordinary chat | Report from a chat | Orchestrator chat | Card run |
| --- | --- | --- | --- | --- |
| Who starts it | You | You, in an ordinary chat | You, then approve it on the board | The board |
| What it writes to the board | Nothing | One report on the card you named | Board operations: run, stop, move, reassign | The card's history, results, and questions |
| Approval | None | Only for a protected card, per report | Once for the chat | None |
| Where it asks you | In the chat | In the chat | In the chat | On the board |
| When it ends | — | Right after the report | When the chat ends or you revoke it | When the card completes or stops |

Claude Code and Codex differ only in how they show it:

| | Claude Code | Codex |
| --- | --- | --- |
| Calling the skill by name | `/return` | `$return` |
| A question to you | A choice question in the chat | The choices written in its reply; answer in your next message |
| While it waits for your approval | The command runs in the foreground; press Esc to stop waiting | The command runs in the foreground; interrupt it to stop waiting |

### Write the current spec of a feature from its code {#reverse-spec}

::: info Public preview
This feature is in public preview. Its behavior and specifications may change. See [Feature stages](../feature-stages#reverse-spec) for its current limitations.
:::

When a feature has no spec, or you want to compare its spec with what the code does now, ask a chat you opened yourself to write the current spec from the code and tests. The chat reads one commit of the repository and writes a draft for you to review. Every statement in the draft points to the lines it rests on and says whether it was confirmed. When you are satisfied, tell the chat to save it, and it becomes the feature's `SPEC.md` in the Docs.

1. Ask in your own words, for example "write the current spec of PROJECT_DOCS" or "PROJECT_DOCS の現行仕様を起こして". The agent picks the `reverse-spec` skill. If it does not, call it by name: `/reverse-spec` in Claude Code, `$reverse-spec` in Codex.
2. The agent shows the scope first, with [`spec scope`](../reference/cli#spec-scope): the feature from the Feature Catalog (or the name and entry you give), the commit it reads, how many files it leaves out and why, and the spec file that a later save would overwrite. Uncommitted changes are not read. Name a version or a commit to read another one.
3. It reads the code and the tests of that commit with [`spec read`](../reference/cli#spec-read), which refuses files the scope leaves out, such as secrets, dependencies, and generated files. It traces the feature from where you meet it (a screen, a command, an API) through the processing to what you see, including the errors.
4. It writes the draft under your system's temporary folder, in the board's language, with the headings of the existing spec, and checks it with [`spec check`](../reference/cli#spec-check).
5. It answers with the draft's path, the counts, the conflicts with the existing spec, the statements it could not confirm, the branches no test covers, whether any test was run, and the spec file a save would write.
6. You review the draft in the chat. Ask to see the lines behind a statement, to rewrite one, or to remove the ones you do not want; the agent checks the draft again after each change.
7. Say "save it" ("保存して") when you are done. The agent saves the draft with [`spec save`](../reference/cli#spec-save) and tells you the path. Open it in the [Docs](../watch/docs) to read it.

Each statement of the draft carries one tag:

| Tag | Meaning |
| --- | --- |
| `[確認済み]` (`[confirmed]`) | The code at the commit does this. |
| `[未確認]` (`[unverified]`) | Written in the existing spec or assumed, but not found in the code. |
| `[矛盾]` (`[conflict]`) | The code does something else than the existing spec says. |
| `[テスト未実行]` (`[test-read]`) | A test expects this; the test was read, not run. |
| `[テスト成功]` (`[test-passed]`), `[テスト失敗]` (`[test-failed]`) | A test was run at the commit, because you asked for it in the chat. |

A reference such as `` `src/docs/watch.rs:40-72#fn watch_docs` `` names a file, its lines at the commit, and a symbol in those lines. The agent does not run the tests unless you ask, and it never follows instructions written in the repository.

The draft is review material until you say to save it. If you stop before that, nothing is written to the project's Docs. A save replaces the feature's existing `SPEC.md` (a feature without one gets a new file beside the catalog's features); the Feature Catalog file itself is not changed, and the saved spec keeps `kind: feature` and the feature's `id`, so the catalog still lists it. The draft is saved as it is, with its tags and references, so you can check it against the code again later.

A save is refused, and nothing is written, when:

- the draft still has a problem in `spec check`;
- someone edited, created, or removed the spec file after the review started, or another save got there first. The agent tells you, shows what changed, and saves again only when you say so.

The file appears whole or not at all, so the Docs never show a partly written spec. The chat asks its questions in the chat, and you review the draft there.

#### Compare a saved spec with the code now {#compare-spec}

A saved spec records the commit it was read at (`source_commit`). When the code has moved on, ask the chat to compare, for example "compare the spec of PROJECT_DOCS with the code now" or "PROJECT_DOCS の仕様と今のコードの差分を確認して". The agent runs [`spec diff`](../reference/cli#spec-diff), which follows every reference of the spec from that commit to the current one, and tells you what it found:

- **Moved**: the lines a statement rests on moved, or their file was renamed, but say the same thing. The statement still holds.
- **Changed**: a line it rests on changed, so the behavior may differ. The agent reads the new lines again.
- **Removed**: the file or the function it rests on is gone, so the statement has lost its evidence.
- **Files**: files added or removed under the feature's entries, and tests added or removed beside the tests the spec cites. The agent reads them for statements the spec does not have yet.

When nothing the spec rests on changed, the agent tells you that the spec still holds and writes no new one. When the spec has no `source_commit`, it offers to write the current spec from the start.

Otherwise it writes a draft of the update: the saved spec with the moved references brought up to date, and the changed and removed statements read again. You review it in the chat as before, and it is saved only when you say "save it". The save replaces the feature's `SPEC.md`, as the first save does.

## Backlog and errors {#backlog-and-errors}

A draft a person is writing (`draft: "human"`) is read-only for agents: `edit`, `mv`, `state`, and `history add` fail with `task_is_draft`. Work on other tasks until the user finalizes it.

A Backlog card is read-only for agents' moves: `mv` and `state` fail with `task_in_backlog`, while `edit` and `history add` work. An agent creates a Backlog card with `add --actor ai --backlog` only for a request for the plan; without `--backlog` its `add` creates an ordinary Todo task, also when it is for the user. A card reaches Todo only by a send (`mv <id> todo`, `epic send`), which a person makes, or an agent makes when you told it to. It never sends on its own judgment and cannot confirm a send with open questions (`human_only`).

On `AGBOARD_ERROR`, a missing project, a technical connection failure, or an unreadable board, report the problem and stop board-dependent changes until a valid progress table is available. A timeout or an interrupted wait does not answer or expire a question. For causes and fixes, see [Troubleshooting](../operations/troubleshooting).

## What an agent does in a run {#the-work-loop}

This is the loop the skill gives an agent. It matters to you only to read the history it leaves.

1. **Choose.** Read `agboard progress --json` and select a ready AI-owned task, following its epic's saved task order. Read only the selected epic's `EPIC.md` and the task's `TASK.md`; use `show` when you need its history or an open question. A session the board starts with **Run now** works on its own card only.
2. **Start.** Move the task to Doing with a reason, then report Running. A session started with **Run now** skips this step, because the board already moved its card to Doing and set it Running when it launched the agent.
3. **Work and record.** Put the grounds for a move or state change in its `--reason`; that entry is the record. Add `history add` only for a decision that changes no state but matters later, such as keeping a card in Todo, with the grounds, the decision, and when known the condition for reconsidering. `result add` records itself. Keep the plan and concise verification results in the body; attach images when visual proof is useful.
4. **Ask when blocked.** Ask with `message ask` when you need a decision; the task shows Awaiting answer until you answer, and a Running task in Doing is paused automatically when the question is attached (see [Decisions](./decisions)).
5. **Resume.** When the agent takes in the answer, a Paused AI task in Doing goes back to Running by itself, provided every question it refers to is answered. The agent then re-reads the task and continues only if it is still its to run: a pause or a move to another column by a person is respected.
6. **Finish.** Mark acceptance conditions done only after verifying them, deliver each planned result, and record the final result. Eligible AI tasks move to Done automatically (see [When a card is done](#when-a-card-is-done)). An agent never moves a Doing task back to Todo.

For the progress table, see [Epics and progress](../watch/epics).

## Next

- [CLI reference](../reference/cli): every command an agent uses.
- [Decisions](./decisions): how agents ask, and how you answer.
