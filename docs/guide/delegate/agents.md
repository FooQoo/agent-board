---
title: Working with agents
---

# Working with agents

This is how you hand work to an agent. You ask in the chat; the agent turns the request into a plan on the board (in the Backlog when you ask for the plan only), asks what it cannot settle, and works through the tasks once the plan has been sent to Todo (by you, or by the agent when you tell it to start) (or at once when you asked for the work itself), stopping for you only when it must. A hook gives the agent a short progress table, and it reports what it does, asks when a decision is yours, and waits for the answer. This page shows how to set up an agent and what the work loop and the delegation flow look like. You can walk through the flow once in the [Quickstart](../quickstart), and the ideas behind it are in [The work model](../work-model).

## Set up your agents {#set-up-your-agents}

Run `agboard setup` once on your computer. It installs the **Agent Board plugin** for Claude Code, Codex, or both. The plugin holds the **Skill** (`agboard`, which tells the agent how to work) and the **Hook** (which hands the agent the progress table).

```sh
agboard setup
```

`setup` works in any folder and needs no project. On a terminal it goes like this:

1. **Agents.** It looks for `codex` and `claude` on your `PATH`. An agent it cannot find is named with the reason. When it finds both, choose **Codex**, **Claude Code**, or **Both** with the arrow keys and Enter. When it finds one, it uses that one.
2. **Plan.** It shows, for each agent, how the plugin will be installed or updated, every settings file it will change, whether the Codex hooks will be trusted, and any step you have to take yourself.
3. **Confirmation.** It asks **Apply these changes?** When Codex is in the plan, the question also says that the Agent Board hooks will be marked as trusted in Codex. Press `y` to go on. Any other answer, Esc, or Ctrl+C changes nothing.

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
- **When it adds context.** At the start of a session the hook adds the whole progress table and the working rules. While the agent works, it adds the table again only when the board changed since the last one it gave that session, or when a new reminder appeared; otherwise it adds nothing. A session you start with **Run now** gets the table at its start like any other, and its first message adds the task and the short rules: the card is already in Doing and Running, so the agent does not start it again and works on that card only; write only to your own cards, record progress with `agboard history add` about every 30 minutes, and ask with `agboard message ask`.
- **Progress table.** The hook supplies the same concise table as `agboard progress`. Done, archived, and Awaiting answer tasks are left out unless you add `--include-awaiting-answer` or `--include-done COUNT` to the hook command (see [Epics and progress](../watch/epics)). If the table exceeds 256 KiB or cannot be read, the agent gets `AGBOARD_ERROR` and must not make board-dependent changes.
- **Turn-end checklist.** When an agent ends a turn, the hook checks a short list of rules and, if any gives an item, returns a checklist once before the agent stops. Items under `Found` (`NG:`) are confirmed by the hook; items under `Check` (`[ ]`) are triggered by the turn and the agent decides whether they apply. The rules cover a question that was put only in the chat instead of on the board, and a result that was not recorded (the turn opened a pull request, pushed, or wrote an image while a task was running, or a finished task has no final result). It reminds at most once per turn, and does nothing in a folder with no project. It does not ask an agent to start a task it paused with a recorded reason, and it asks to start the same task at most once per session. In a session started with **Run now**, it never asks the agent to start or pick up a task, or to review the board, because that session works on its own card only. Codex needs this hook trusted: run `agboard update` after upgrading.

### What agents may edit

- Agents may edit only a non-draft task's `TASK.md` and an epic's `EPIC.md`, as the project's `README.md` allows.
- `task.json` holds metadata and is changed through the CLI. `TASK.md` holds the body, the acceptance conditions, and the history.
- Task operations add history automatically; a decision that changes state goes in the `--reason` of the move or state change, and one that does not but matters later is added once with `history add`. Plans and concise verification results in the body.
- Agents never edit `epic.json` or `project.json`, never delete task or epic folders, and never put machine-specific absolute paths in shared files.

The format is in [Markdown file format](../reference/file-format).

Agents write history in the language saved in the settings, and in the task body's language when none is saved. Generated notes, from the browser, the CLI, and automatic completion alike, use the language saved in the settings; a change applies to the next note. Only when no language has been saved do browser operations use the screen language, and CLI operations and automatic completion use Japanese when the body contains Japanese characters, otherwise English; empty bodies and the default template use the title. Existing history and reasons you entered stay unchanged.

## Choose the tool of an agent {#choose-the-tool}

Each agent can record which AI tool runs its tasks, **Codex** or **Claude Code**. The choice is optional. It is the tool that runs a task given to that agent: **Run now** in the task details uses it. Sending a task from the Backlog to Todo does not start it. A task whose agent has no tool cannot be run, and **Run now** is hidden for it, so choose a tool for the agent first.

In **Settings → Agents → Edit**, set **Concurrent sessions** to a whole number of at least 1. The default is 3. The agent’s board-started runs and plans share that limit. When its slots are full, the next run waits and the run log shows the agent’s name and limit. Other agents can start within their own limits.

The button sits beside the card's agent in the task details, on a PC and on a phone. Right after the details open it reads **Loading…** and cannot be pressed, at the same size as the button that replaces it, so the header does not move. Then it becomes one of these:

- **Run now**, on a card outside an epic that has never run. Pressing it once starts the card's agent and opens the card's run log. When every session of the agent is in use, the log shows the run as queued. While the start is on its way, the button swaps its icon for a spinner while keeping its label and cannot be pressed again, so it starts one run. When the run cannot start, the spinner clears, the reason appears beside the button (under it on a phone), and you can press it again.
- **Execution log**, on a card that is queued, running, or has run before, and also when the board could not read the card's run. It opens the log, where you run the card again, resume it, or stop it; those buttons also swap their icon for a spinner while waiting for a response and block repeat presses. When a run ends, a line beside the button says how: for example that it stopped waiting for approval and which tool was denied, that it exited with an error status, or that it exited normally without finishing the task.
- **Run epic**, on a card of an epic that has never run; see [Run an epic](../watch/epics#start-from-a-card). While the start waits for a response, its icon turns into a spinner while keeping its label and blocking repeat presses.

A completed card keeps the **Execution log** button when the card or its epic has a recorded run, and hides it when none exists. Opening the log from a completed card shows it read-only: you can read the conversation and follow any new output, without the message field or the run, stop, and resume controls.

An agent that runs over ACP, such as Antigravity, can search and read the repository with commands like `rg`, `grep`, `cat` and `git log`.

When the board denies one of an agent's operations, it refuses that operation only:

- **The denied operation does not run.** The run itself goes on, on a card and in an epic run alike.
- **The agent is told why.** It also learns which commands it may use instead, and carries on with the allowed work in the same session. If it stops at the denial, the board sends it one more message in the same session that names the denied operation and asks it to go on. It does this after each new denial, up to five times in a run.
- **You can read the reason in the run log.** Each denied operation is a warning line there, with the reason, and each message to the agent is a line too.

When the work cannot be done without the denied operation, the agent asks you on the board, or records in the card's history what is left undone and why. The card is not counted as done: it moves to Done only when the agent records its final result, and the board holds a final result whose acceptance conditions are unmet. If the run ends without a commit or a progress record, it is not counted as finished either: the run log and the card's history name the denied operation and the reason, and you can run the card again from its run log.

When the board launches the agent, the card moves from Todo to Doing and shows Running, with one history entry saying that the board started the agent. A card already in Doing goes to Running. This happens when the agent is launched, not while the run is queued, so a queued card stays in Todo. When the run ends, the card goes to Paused and stays in Doing. A card the board cannot change, such as a draft or a card that waits for an answer, keeps its state, and the run still starts. A session you start yourself in a terminal does not change the card; the agent starts its task as described in [The work loop](#the-work-loop).

A run started this way can run `agboard`, the build and test tools, and local commits without asking, and nothing else; see [Sessions the board starts](../../dev/concepts/security.md#sessions-the-board-starts).

1. Open **Settings** and choose **Manage** in the **Agents** row. The **Agents** dialog shows one row for each agent: its name, and under it chips for its tool, its role, the number of sessions it may run at once, and whether a session is using it (**In use**) or it is **Waiting**, the same words as the run states. **Edit** on a row opens the form for that agent. Below the agents, **Orchestrators** only says whether a chat is **Connected** to manage the board; while one is, **Revoke** ends the connection. The dialog shows no contact details, and no line about the terms of a provider: those are yours to settle with the provider.
2. To set or change the tool of an agent, choose **Edit** on its row, choose **Codex** or **Claude Code** under **Tool**, and choose **Save**. An agent that has no tool shows **No tool** until you choose one.
3. To register another agent, choose **Add agent**, enter a name, the tool, and the role, then choose **Save**. The tool can stay **No tool** and the role **None**.

An agent can have two roles. An agent with the planning role can plan your requests, and an agent with the execution role can carry out cards. When a card or request does not name an agent, the board uses the first agent, in the order they were registered (A-1, A-2, and so on), that has the needed role: a new AI card goes to the first agent with the execution role, and a request that names no card is planned by the first agent with the planning role. In **Ask AI** you can choose another agent for one request; it plans the request and takes the cards the plan makes (see [Editing and image attachments](../watch/editing)). If the project has no agent yet, the first AI card you create also creates one, with both roles. If agents exist but none has the execution role, the card is created with no agent, and starting it fails until you give an agent that role.

### Choose roles {#choose-roles}

- **Role.** Choose **Edit** on an agent, choose **None**, **Planning**, **Execution**, or **Planning and execution** under **Role**, and choose **Save**. An agent with no role is never picked automatically; it works only on cards you give it.
- **Which agent is used.** The role of each agent decides it, and nothing else is saved. If you take a role away from an agent or delete it, the next pick moves to the next agent that has the role. If no agent has the role, the board says so and asks you to give one in settings.

`agboard agent ls` shows the roles and the tool of each agent.

## The work loop {#the-work-loop}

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
    V --> DN["Final result recorded and planned results delivered: moves to Done automatically"]
    L -. nothing can proceed .-> W["snapshot, then wait"]
    W --> P
```

1. **Choose.** Read `agboard progress --json` and select a ready AI-owned task, following its epic's saved task order. Read only the selected epic's `EPIC.md` and the task's `TASK.md`; use `show` when you need its history or an open question.
2. **Start.** Move the task to Doing with a reason, then report Running. Review a user-owned task only when it affects the work. A session started with **Run now** skips this step, because the board already moved its card to Doing and set it Running when it launched the agent.
3. **Work and record.** Put the grounds for a move or state change in its `--reason`; that entry is the record. Add `history add` only for a decision that changes no state but matters later, such as keeping a card in Todo, with the grounds, the decision, and when known the condition for reconsidering. Reading the list needs no entry, and `result add` records itself. Keep the plan and concise verification results in the body; attach images when visual proof is useful.
4. **Ask when blocked.** Ask with `message ask` when you need a decision; the task shows Awaiting answer until you answer, and a Running task in Doing is paused automatically when the question is attached (see [Decisions](./decisions)). An agent pauses a task itself only when the stale-running reminder flags it and it is not working on it (see below).
5. **Resume.** When the agent takes in the answer, a Paused AI task in Doing goes back to Running by itself, provided every question it refers to is answered; while another referenced question is open, it stays Paused. The agent then re-reads the task and continues only if it is still its to run: a pause or a move to another column by a person is respected, and the agent follows the task's current state. It reads the task and history and reconsiders the plan.
6. **Finish.** Mark acceptance conditions done only after verifying them. Eligible AI tasks move to Done automatically when the agent records the final result and every planned result has arrived. An agent never moves a Doing task back to Todo.
7. **Wait.** If no work can proceed, wait for a change (see below).

For the progress table, see [Epics and progress](../watch/epics).

When an agent plans a card, it writes what the card must do as acceptance conditions (the finished behavior, never tests or CI) and what it will deliver as planned results, such as a report of what was made, or a merged pull request when the work needs one. Each card is sized to one pull request, and when the agent is unsure it plans one pull request for the whole epic in the last card. A card is complete when its planned results have arrived: the agent records the final result, a report of one to three lines in your words, and the card moves to Done by itself. If a condition is still unmet when the agent tries to finish, the board holds the result and asks you what to do (see [Decisions](./decisions)). When the agent leaves the plan or skips a card, it decides, goes on, and tells you with a notice that needs no answer.

After reading an editable AI task, the agent shortens an unclear title to describe the affected area and requested change before starting work. The original request and images stay in the task body and attachments. An already clear title stays as it is. This happens in the agent session; the form still initially uses the request's first non-empty line. Completed tasks are not renamed by the agent.

### Break a request into tasks

When you ask an agent for work that is more than one task, it decides what you asked for. If you ask for the plan only, it puts a plan in the Backlog: an epic with its goal, scope, and completion conditions, and the tasks in the order they will be done. Backlog cards mean "do not start", so nothing starts until you send them to Todo (see [Backlog and errors](#backlog-and-errors)). If you ask it to carry out the work, it creates ordinary Todo tasks and goes on once its questions are answered, without asking you to approve a start; only tasks that are ready in Todo are handed to the agent. If it is unclear whether you want the plan only or the work done, it asks you with a question before it makes the plan, and your answer on the board holds after the agent restarts and in another session. Questions on a Backlog card are answered and the plan is revised in the chat, but the work on it is not handed out until you send it to Todo. Until the Backlog lane of a later release arrives, a Backlog card shows as an ordinary Todo card with a **Draft** badge, and you can open it and read the plan while the agent asks about it.

1. **Questions about the plan.** The agent asks what it cannot settle itself, as ordinary questions with choices and a recommendation. A task that refers to an open question shows **Awaiting answer** until you answer.
2. **Revisions.** The agent changes the epic and the tasks as your answers say, and asks more questions if something is still open.
3. **Send.** A Backlog plan starts only when you say so. Tell the agent in the chat ("start it"), and it sends the plan with `agboard epic send <EPIC-ID> --actor ai` or `agboard mv <id> todo --actor ai`, recording in the reason that you told it to. The agent never sends on its own judgment, even when the plan looks ready. You can also send it yourself, from the board or with `--actor human`. If a question on one of the tasks is still open, the send is refused (`send_with_open_questions`) until you confirm it with `--force`; an agent cannot confirm it (`human_only`). The history records "A person sent the task to Todo." or "An agent sent the task to Todo." with the agent's reason.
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

The agent writes its chat replies in the language you use with it, even after long English tool output.

Everything it puts on the board follows the language you chose in the board's settings, English or Japanese: card titles and bodies, acceptance conditions, epics, questions and choices, history reasons, and results. This holds whatever language your request or the tool output was in, and the sessions the board starts are told the language too. After you change the setting, the next thing the agent writes uses the new language. If the agent writes in the other language, the command is refused with `content_language_mismatch`, nothing is saved, and the agent rewrites the text and tries again. Quotes, names, code, and identifiers stay as they are, and text you wrote yourself or that is already saved is never checked. When no language is saved, the agent follows the language you use with it.

When nobody is in the conversation, such as during a long unattended run, the agent asks only on the board.

The agent posts a [notice](./decisions#notices) with a plain `--no-wait` when it decided something and kept going, and uses `--no-wait --kind decision` only when you explicitly ask it to register a question and return immediately. If the board is unavailable, it reports the problem and waits to ask there.

### Sleep mode {#sleep-mode}

For daily sleep, set a [sleep schedule](../watch/board#mode) on the board.

When you go away on purpose, switch the project to sleep mode (`agboard mode sleep`). In sleep mode the agent does not bother you: the questions it would ask are decided by a subagent. The agent holds a question only when it truly needs you. A held question is not shown on the board, not notified, and not sent to the chat, and the task it belongs to does not wait for it. The board shows how many questions are held in the **Sleep** indicator. When sleep ends, whether you switch the mode or the daily window ends, all held questions reach you at once, in the order they were held, and behave like ordinary questions. The agent can withdraw a held question it no longer needs, and a withdrawn one is never delivered. The agent has a subagent decide, based on the existing code, the project's docs, and the answers you gave to earlier questions, and then continues with the conclusion without waiting. Work that only you can do, such as a check on a real device, is left undone; the agent notes in the task history that you need to complete it and why, and moves on to other work. The one exception is an urgent question (`message ask --urgent --reason`): it is not held. It reaches you at once with a mark and the reason, and the agent uses it only before an irreversible action, before an action with external effects, or when its work is truly blocked.

When you come back, the task's history shows each decision: what the question was, what was chosen, who decided (`subagent:NAME`), why, and what it rests on (code, documents, or past questions such as `Q-12`). If you disagree, tell the agent and it changes course. `agboard mode sparring` returns to the default, where the agent asks you again. The commands are in [Sleep mode](../reference/cli#sleep-mode).

### When a card changes hands {#when-a-card-changes-hands}

When you give a card to another agent, the card stays in its lane and the history gets one entry that says which agent it was taken from and which it was given to. A card that was running goes back to waiting. The new agent is handed the card and the answers to the questions the previous agent left open, so you do not answer again or explain in the chat. Each session is shown only the work of its own agent, and the previous agent's session is refused if it still tries to change the card.

The cards of an epic share one agent, because one session runs the whole epic. When you change the agent of a card of an epic that is not done, every AI card of the epic that is not done or archived gets the same agent in the same change. Each card that followed gets one history entry: "A card of the epic changed its agent, so the agent is now (agent name)." Done and archived cards and your own cards keep their agent. While a card of the epic is running, nothing changes, and the board tells you which card is running; stop that run first. A card outside an epic changes alone.

To give all the open cards of an epic to another agent at once, run `agboard epic assign <EPIC-ID> --agent <agent>` yourself in a terminal; add `--dry-run` first to see the list. Done and archived cards are left alone, and a card that changed meanwhile is skipped without stopping the rest. An agent cannot run this command, so ask it in the chat and it will tell you to run the command. See [Give an epic's cards to another agent](../reference/cli#epic-assign).

### Stop a run {#stop-a-run}

You can stop a run the board started. The agent is asked to stop what it is doing, and a run that does not leave within a few seconds is ended. The card goes to Paused, and its history gets one entry, "A person stopped the run." The agent's session stays saved, so the next note you send to the card resumes it from where it stopped. While the card is stopped, **Run now** does not start another run; send a note instead. Only you can stop a run from the board: an agent cannot stop its own or another agent's run. Stopping a card that is not running changes nothing.

### Resume a stopped run with another agent {#resume-with-another-agent}

When a run has stopped, the bar under its log shows why it stopped and offers **Resume** with a choice of agent. The choice is the same agent chip as in **Ask AI**: it shows the agent and its tool, and pressing it opens a drawer of the agents (a dialog on a PC, a bottom sheet on a phone). As in **Ask AI**, the chip sits on the left and the button on the right of the same row, on a PC, a tablet, and a phone; the **Run** button of a card that has never run has the same chip beside it. On a narrow screen the chip cuts a long agent name and leaves out the tool, so the button keeps its whole label. When only one agent can run cards, there is no chip and the button takes the whole row. It starts on the agent the card runs with now, and **Resume** continues its saved session, which is cheap and keeps what the agent already knows.

Choose another agent and the button reads **Change agent and resume**. Another agent cannot take over a saved session, so it starts a new session in the same worktree and on the same branch, and its first message carries what the earlier runs did: the state of the worktree, the recent history of the card, and a summary of the run logs, with secrets hidden. Commits already made stay. The card is given to the new agent, as when you change its agent in the card. There is no other screen for this: the same bar, on a phone too, is the one place.

So that a resumed run does not stop at the same place again, the board puts a short note before its first message, and adds one line to the card's history that says the same:

- **An operation was denied.** The note names the denied operations and lists what the session may run.
- **The run ended with acceptance conditions unmet.** The note lists the conditions that are not met.
- **The run recorded nothing for a while.** The note asks the agent to report its progress first.

The board starts a new session with the run logs by itself when it cannot resume the saved one, and one history entry says why. From a chat you approved as an orchestrator, `agboard orchestrate run <task> --agent <A-n>` does what the button does; the board refuses an agent without the execution role or without a tool, and says which.

### Automatic recovery {#automatic-recovery}

The board resumes some stopped runs by itself, within bounds, so that a small trouble does not wait for you. Each one is a single line in the card's history, and it never notifies you.

| The run stopped because | The board does | How many times |
| --- | --- | --- |
| It failed, or the start failed after its own retries | Resumes the saved session with the same agent. | 3 |
| It recorded nothing for the stall time | Stops it and resumes the saved session with the same agent, asking it to report progress. | 2 |
| An operation was denied | Resumes with the same agent and tells it what is allowed. | 1 |
| It ended with acceptance conditions unmet | Resumes with the same agent and names the conditions. | 1 |
| The agent reached its usage limit, or needs to be signed in | Hands the card to another live agent that has the execution role and a tool and is not at its own limit, in ID order. It works in the same worktree and branch, with the run logs in its first message. | 2 hand-overs |

A usage limit with no other agent to take the card is waited out; the run continues when the limit ends. No other stop ever changes the agent. A retry waits longer each time (30 seconds, then 60, then 120), and the counts start again when the card makes progress, meaning an acceptance condition is met or a result is delivered. Counts older than six hours are forgotten. `AGBOARD_RECOVERY_DELAY_SECS` sets the first wait. A card of an epic is left to the epic's own run, which is recovered the same way: the same bounds, the same hand-over to another agent (in the epic's worktree and branch), and a question about the epic when the board gives up. The hand-over line is written in the history of the epic's first open card.

Three limits keep the recovery from running away. It looks only at a stop that happened while the server was running and is not older than two hours (`AGBOARD_RECOVERY_WINDOW_MINUTES` changes it), so installing a new version does not wake every old stop at once. A card gets at most eight automatic recoveries in 24 hours, however much progress it makes. And you can turn all of it off, retries and hand-overs alike, with `"autoRecovery": false` in `agent-policy.json` in the data area, or with `AGBOARD_AUTO_RECOVERY=0`. A hand-over waits 30 seconds first (`AGBOARD_RECOVERY_SWITCH_DELAY_SECS`).

When the bounds are used up, or only a person can go on (an agent needs to be signed in and no other agent can take over), the board raises a question for the card, in plain words and in the board's language: "Card #12 (title) cannot move on by itself: the agent reached its usage limit, and no other agent can take the card over." Its choices are the actions: **Resume with** the same agent, **Resume with** another agent (one choice for each agent that can run cards), or **Stop here**. Choosing one makes the board do it. The question is a decision like any other: it is notified, it is held while sleep mode is on, and it closes when you answer. After **Stop here**, nothing resumes the run again.

## When a card waits for an answer {#awaiting-answer}

When a task the agent is working on in Todo or Doing is Awaiting answer, the agent waits for that answer before it continues that task, and goes on with other work in the meantime. An AI task in Backlog or Done with an open question is left alone. When the answer is taken in, a Paused task in Doing goes back to Running by itself, and a task that a person paused or moved to another column keeps its current state.

## Pausing and progress notes {#pausing-and-progress-notes}

An agent pauses a task in one case: when the reminder says a Running task has had no history entry for 30 minutes and the agent is not working on it, it runs `state <id> paused --actor ai --reason "<why>"`, and an agent that is working on it keeps going. When it is blocked on a person, it asks a question so that the task shows Awaiting answer; for any other cause it records why with `history add`. The same reminder asks the agent to write down what it has confirmed so far, or what blocks it, about every 30 minutes while the card is in progress; a note recorded earlier, a state change, or a hand-over restarts the 30 minutes. Only the agent the card is assigned to now is asked, and nothing is asked once the work ended, the card moved to Awaiting answer, or the agent changed. This also works for a session started with **Run now**, because the reminder arrives with the progress table after each tool call, not only when a turn ends; for Codex the plugin hooks must be trusted. The board never writes a progress note on the agent's behalf.

## Backlog and errors

A draft a person is writing (`draft: "human"`) is read-only for agents: `edit`, `mv`, `state`, and `history add` fail with `task_is_draft`. Work on other tasks until the user finalizes it.

A Backlog card is read-only for agents' moves: `mv` and `state` fail with `task_in_backlog`, while `edit` and `history add` work. An agent creates a Backlog card with `add --actor ai --backlog` only for a request for the plan; without `--backlog` its `add` creates an ordinary Todo task, also when it is for the user. A card reaches Todo only by a send (`mv <id> todo`, `epic send`), which a person makes, or an agent makes when you told it to. It never sends on its own judgment and cannot confirm a send with open questions (`human_only`).

On `AGBOARD_ERROR`, a missing project, a technical connection failure, or an unreadable board, report the problem and stop board-dependent changes until a valid progress table is available. A timeout or an interrupted wait does not answer or expire a question. For causes and fixes, see [Troubleshooting](../operations/troubleshooting).

## Next

- [CLI reference](../reference/cli): every command an agent uses.
- [Decisions](./decisions): how agents ask, and how you answer.
