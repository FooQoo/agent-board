---
title: Working with agents
---

# Working with agents

You open a chat with Claude Code or Codex in your project folder, as you always do. The agent reads the board with the `agboard` command, plans the work as tasks, and reports on each task as it goes: it moves it, says whether it is working on it, writes down its decisions, and records what it delivered. The board keeps what the agent reports and shows it to you.

The board never starts, stops, or supervises an agent, and it never touches what the agent is doing. You talk to the agent in its chat, and the agent asks you there when it needs you.

```mermaid
flowchart LR
    U["You: ask in the chat"] --> A["Agent in your chat"]
    A -- "agboard: add, mv, state, history, result" --> B[("Board")]
    B -- "progress table (Hook)" --> A
    B --> W["You: watch the board and the Lamp"]
```

## Set up your agents {#set-up-your-agents}

Run `agboard setup` once on your computer. It installs the **Agent Board plugin** for Claude Code, Codex, or both. The plugin holds the Skills (`agboard`, which tells the agent how to work with the board, and a few more for single jobs) and the Hooks (which hand the agent the progress table and send the chat's state to the [Lamp](../watch/lamp)).

```sh
agboard setup
```

`setup` works in any folder and needs no project. On a terminal it goes like this:

1. **Agents.** It looks for `codex` and `claude` on your `PATH`. An agent it cannot find is named with the reason. When it finds both, choose **Codex**, **Claude Code**, or **Both** with the arrow keys and Enter. When it finds one, it uses that one.
2. **Plan.** It shows, for each agent, how the plugin will be installed or updated, every settings file it will change, whether the Codex hooks will be trusted, and any step you have to take yourself.
3. **Confirmation.** It asks **Apply these changes?** When Codex is in the plan, the question also says that the Agent Board hooks will be marked as trusted in Codex. Press `y` or Enter to go on. `n`, Esc, or Ctrl+C changes nothing.
4. **Remote access (optional).** After the plugin is installed, it asks whether to set up the phone connection through Tailscale now; the default is no. If you answer yes, it checks that Tailscale is ready and says what to do next if it is not. This is the same step as [`agboard setup remote`](../reference/cli#save-the-remote-access-settings), which you can also run later.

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

Writing the files does not mean the agent has loaded them. Start a new Claude Code session, or restart Codex, after setup. In Claude Code, review the hooks with `/hooks`. In Codex, setup has trusted the Agent Board hooks when you agreed; you can review them with `/hooks`.

### Update the plugin {#update-the-plugin}

After `brew upgrade fooqoo/tap/agboard`, the plugin updates itself. When a new agent session starts, the Hook compares the plugin the agent runs with the one your `agboard` ships. If they differ, it reinstalls the plugin from the tag of your `agboard` version in the background, and the agent tells you so; the new plugin applies from the next session. Nothing is asked. For Codex, the update also marks the Agent Board hooks as trusted, but only when the hook definition it installed is exactly the one your `agboard` ships. Run `agboard update` yourself in these cases:

- **Codex, when the hook definition is not the one `agboard` ships.** Nothing is trusted and the agent tells you: run `agboard update` once (it asks the same question as `setup`).
- **The automatic update could not finish**, for example with no network to GitHub. It is not tried again for six hours; run `agboard update` to try now.
- **The plugin is broken or was changed by hand.** `agboard update` always reinstalls it.

To turn the automatic update off, set `AGBOARD_NO_PLUGIN_AUTO_UPDATE=1` in the environment of the agent.

```sh
agboard update
agboard update --yes
```

`update` handles every agent that has the plugin; `--agent` limits it to one. It shows the plan and asks the same way `setup` does; `--yes` answers in advance and `--dry-run` shows the plan only. It changes no settings file. An agent without the plugin is skipped with a note to run `agboard setup`.

## What the plugin adds to a chat {#what-the-plugin-adds}

### The Skills {#skills}

| Skill | What it does |
| --- | --- |
| `agboard` | How to work with the board: read the progress table, plan tasks, report lanes and run states, record decisions and results. The instructions come from `agboard skills`, so they always match your `agboard`. |
| `return` | Puts the outcome of an ordinary chat on an existing card (see [Return work from an ordinary chat](#return-from-chat)). |
| `reverse-spec` | Writes the current spec of a feature from its code (see [below](#reverse-spec)). |
| `remote` | Gives you the phone address and passcode of [remote access](../watch/remote-access). |

You do not call them by name: ask in your own words, and the agent picks the Skill. To call one by name, use `/name` in Claude Code and `$name` in Codex.

### The progress table {#progress-hook}

`agboard hook --agent claude` (or `codex`) runs when a session starts, resumes, is cleared, or is compacted, and after each tool (in Claude Code also after a failed tool). It adds the progress table, the same table as `agboard progress`, to the agent's context. It never blocks the agent or changes a tool's result.

- **Folder resolution.** The command has no project name or session ID. It reads `cwd` from its input and uses the nearest registered ancestor folder. In a folder with no binding it prints nothing and exits normally, so it does not disturb work in other folders. A broken binding, a deleted project, or an unreadable `cwd` gives `AGBOARD_ERROR`; it never guesses another project.
- **When it adds context.** At the start of a session it adds the table and the working rules. After that it adds the table again only when the board changed since the last one that session got, or when a reminder is due.
- **What the table holds.** Epics in order and the tasks that are not Done or archived, with their lane, run state, owner, and acceptance count; no bodies or history (see [Epics and progress](../watch/epics)). If the table exceeds 256 KiB or cannot be read, the agent gets `AGBOARD_ERROR` and makes no board-dependent change.

When no server is running, the Hook starts one in the background without waiting, so that automatic Done works while an agent only uses the CLI. Set `AGBOARD_AUTOSTART=0` to turn this off.

### The inventory reminder {#inventory-reminder}

When a project has tasks in Doing, about every 30 minutes the Hook adds an `AGBOARD_INVENTORY` reminder that lists them. The agent does not stop its work for it: at its next natural pause it reads the tasks and sends all the updates in one `agboard inventory` call, so the board catches up with what really happened.

Hooks run on the agent's events, not on a clock, so the reminder comes with the first tool use after the 30 minutes. One clock is kept per project and shared by every chat, so two chats are not both asked. See [Planned tasks and inventory](./inventory).

### The Lamp hook {#lamp-hook}

`agboard lamp hook --agent claude` (or `codex`) runs on the chat's events: a prompt, a tool, a permission request, a subagent, the end of a turn, the end of the session. It sends the chat's state to the [Lamp](../watch/lamp), which shows at a glance which chats wait for you. It runs asynchronously, prints nothing, always exits normally, and never blocks the chat. It sends no prompt, answer, command, or file contents.

## Work on the board from a chat {#the-work-loop}

Ask in the chat in your own words. The agent follows the `agboard` Skill:

1. **Plan.** For a request that needs more than one task, the agent registers an epic and its tasks in order, each with at least one acceptance condition. When the plan is settled in the chat, it registers all of it at once with `add --batch` (see [Planned tasks and inventory](./inventory)). A request for the plan only goes to the Backlog, which means "do not start yet"; a request for the work itself goes to Todo. When it is unclear which you mean, the agent asks.
2. **Choose.** It reads the progress table and picks a ready task of its own, following the epic's order, then reads only that task's `TASK.md` and its epic's `EPIC.md`.
3. **Start.** It moves the task to Doing and reports that it is working on it.
4. **Work and record.** The reason of each move or state change is the record of that decision. A decision that changes nothing on the card but matters later is written once with `history add`. As soon as there is something you can look at, it records a result.
5. **Check and finish.** It checks each acceptance condition after verifying it, delivers the planned results, and records the final result, one to three lines on what was made. The task then moves to Done by itself.

These are the commands it runs, with your project's name:

```sh
agboard progress --json
agboard --project "My project" mv 12 doing --actor ai --reason "Start"
agboard --project "My project" state 12 running --actor ai --reason "Working"
agboard --project "My project" history add 12 --reason "Kept the old API: the mobile app still calls it"
agboard --project "My project" acceptance check 12 AC-1
agboard --project "My project" result add 12 --summary "Dark mode is on the settings page" --final --actor ai
```

### Run states {#run-states}

The run state on a card is what the agent last reported with `agboard state`. The board stores it as it is and does not work it out from anything else.

- **Idle**: not being worked on.
- **Running**: the agent is working on it. Only an AI task in Doing can be Running.
- **Paused**: the agent stopped working on it before it was finished. An agent sets this only when the stalled-task reminder flags a Running task with no history for 30 minutes and the agent is not working on it.

Moving a task to Todo or Done resets it to Idle. A Running task means "the agent said so last", not a live check; the [Lamp](../watch/lamp) shows whether the chat itself is working.

### When a card is done {#when-a-card-is-done}

A card is done when the results it planned have been delivered and its conditions are met.

- **A plan before the work.** An AI card has at least one acceptance condition, which describes the finished behavior, and planned results, which say what it will deliver. Without a condition the board refuses to send an AI card to Todo or move it to Doing; a Backlog card can be saved without one. If no results are planned, the board adds one final result, "A report of what was made (1 to 3 lines)". A card that is yours needs neither.
- **Automatic Done.** Once the final result is recorded, every planned result has arrived, and every condition is checked, the card moves to Done by itself, as long as the server is running.
- **Conditions unmet.** The board refuses a final result while a condition is unmet (`acceptance_unmet`) and saves nothing. The agent meets the condition, or asks you in the chat whether to change it.
- **Pull requests.** The board does not check whether a pull request was merged: when a planned result says merged, the agent checks before it records the result.
- **After the fact.** A result counts when it is recorded. You read it afterwards, and tell the agent in the chat if you disagree.
- **Epics.** An epic is complete when every card of it is Done or archived (see [Epics and progress](../watch/epics)).

### When the agent needs you {#asking-you}

The board takes no questions. The agent asks you in its own chat, with choices and a recommendation, and only when your intent is unclear, your preference decides it, an action cannot be undone, or the work grows beyond what you asked. It decides everything else itself, and writes a decision down only when it matters later. To see which chats are waiting for you, look at the [Lamp](../watch/lamp).

### What agents may edit

- Agents edit only a non-draft task's `TASK.md` and an epic's `EPIC.md`. For a task in Doing or later they use `agboard edit` and `agboard acceptance check` instead of editing the file.
- A task's metadata is in the board's database and changes only through the CLI. `TASK.md` holds the body, the acceptance conditions, and the history.
- A draft you are writing (`draft: "human"`) is read-only for agents: `edit`, `mv`, `state`, and `history add` fail with `task_is_draft`.
- A Backlog card is never started by an agent: `mv` and `state` fail with `task_in_backlog`. It reaches Todo only when you send it, or when you tell the agent to.
- Agents never delete tasks, epics, or projects, never move a Doing task back to Todo, and never put machine-specific absolute paths in shared files.

The format is in [Markdown file format](../reference/file-format).

Everything an agent writes on the board, from titles and bodies to history and results, follows the language saved in the board's settings. A write in the other language is refused with `content_language_mismatch`, and the agent writes it again. Its chat replies follow the language you use with it.

On `AGBOARD_ERROR`, a missing project, or an unreadable board, the agent reports the problem and makes no board-dependent change. For causes and fixes, see [Troubleshooting](../operations/troubleshooting).

## Return work from an ordinary chat {#return-from-chat}

When you fixed something in a chat without a card, one sentence puts the outcome on the card it belongs to.

1. Ask in your own words, for example "return this to #42" or "この結果を #42 に戻して". The agent picks the `return` skill; if it does not, call it by name.
2. The agent saves one report on card #42 with `agboard result return`: what was changed, what it actually checked in the chat, and the link of the pull request when there is one. It asks you first, in the chat, only when the card, the part of the work, or the request itself is unclear.
3. It answers with the card's number and title and what was saved. When you asked it to finish the card but the card cannot complete yet (for example, a condition is unmet or nothing was checked), it says so, and the report stays a report.

After that the chat is an ordinary chat again. A card number you mention in passing, such as "the same bug as #42", saves nothing.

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

## Next

- [Planned tasks and inventory](./inventory): register a plan at once and take stock of the tasks in progress.
- [Lamp](../watch/lamp): see which chats wait for you.
- [CLI reference](../reference/cli): every command an agent uses.
