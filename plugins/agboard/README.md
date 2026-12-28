# The Agent Board plugin

This folder is the Agent Board plugin for Claude Code and Codex. It holds five Skills, three hooks, and the launcher that runs the `agboard` program:

- The `agboard` Skill: how to work with the board.
- The `return` Skill: puts the outcome of an ordinary chat on an existing card.
- The `reverse-spec` Skill: writes the current spec of a feature from its code.
- The `remote` Skill: the phone address and passcode (`/agboard:remote` in Claude Code).
- The `board` Skill: opens the board, stops the local server, gives the phone address, or lets the agents edit the shared files (`/agboard:board [open|stop|phone|access]` in Claude Code, `$board` in Codex).
- The session-start Hook, `scripts/session-start`: downloads the program when it is missing, or once a day a newer release, then sends the first Lamp event.
- The progress Hook, `agboard hook`: hands the agent the progress table and the inventory reminder.
- The Lamp Hook, `agboard lamp hook`: sends the chat's state to the Lamp board.

The board never starts, stops, or supervises an agent; the agent reads the board with `agboard` and reports on it. Install the plugin with each agent's own plugin command:

```sh
# Claude Code
claude plugin marketplace add FooQoo/agent-board
claude plugin install agboard@agboard

# Codex
codex plugin marketplace add FooQoo/agent-board
codex plugin add agboard@agboard
```

For browser operations, CLI examples, and shared-file editing, see the [usage guide](https://fooqoo.github.io/agent-board/guide/), in particular [CLI reference](https://fooqoo.github.io/agent-board/guide/reference/cli) and [Editing and image attachments](https://fooqoo.github.io/agent-board/guide/watch/editing).

The progress Hook reads the same read-only progress table as `agboard progress --json` when a session starts and after tools run, and passes it to the agent as `additionalContext`. The `agboard` skill (its text is printed by `agboard skills`) describes how to choose work from that table, read only the needed plan and task files, record work, and verify acceptance conditions.

## Resolve the project from the working folder

The progress Hook runs a fixed command such as `agboard hook --agent claude`; it contains no project name, session ID, shell variables, or substitutions. The hook reads `cwd` from its JSON input and resolves the nearest registered ancestor folder. If `cwd` is absent, it uses the hook process's current folder. An explicit `--project NAME` overrides folder bindings. A folder with no binding at all produces no output and exit code 0, so a Global Hook does not disturb other folders. A malformed binding, a deleted bound project, or an unreadable `cwd` produces `AGBOARD_ERROR`; the hook never guesses another project.

The `AGBOARD_PROGRESS` payload contains project metadata, versions, paths to each epic `EPIC.md` and task `TASK.md`, and each eligible task's ID, title, owner, lane, run state, and acceptance count. It excludes Done and archived tasks, and omits bodies, history, and image data. Human-owned tasks and a person's drafts remain visible, each with its `draft` owner (`null` or `human`); do not take work assigned to a person or a draft. Backlog tasks are not eligible work and are never started by an agent. Read only the plan and task files needed for the selected work. If the complete progress table exceeds 256 KiB or cannot be read, the agent gets `AGBOARD_ERROR` and must not make board-dependent changes. The hook never truncates the table and never blocks or changes the original tool result.

## The inventory reminder

When the project has tasks in Doing, the progress Hook also adds an `AGBOARD_INVENTORY` reminder about every 30 minutes after a tool. It lists the Doing tasks and asks the agent, at its next natural pause and without stopping its work, to read them with `agboard --project NAME ls --json` and send every update in one call to `agboard --project NAME inventory --file -`. Hooks run on agent events, so the reminder comes with the first tool use after the 30 minutes. The time is kept once per project and shared by every session, so two chats are not both asked; the first time a project is seen only starts the clock, and an `agboard inventory` call restarts it.

## The Lamp Hook

`agboard lamp hook --agent claude|codex` is registered as an asynchronous hook on the chat's events. It sends the chat's name (or its folder), its state, the tool name, and the kinds of running subagents to the local board's Lamp. It prints nothing, always exits 0, never blocks the chat, and never sends a prompt, an answer, a command, file contents, tool input or output, or subagent instructions. See [Lamp](https://fooqoo.github.io/agent-board/guide/watch/lamp).

## Image attachments

Image attachments follow the same project and task boundaries. Use `agboard --project NAME attachment add <task-id> --file PATH --actor ai|human` to add an image, `agboard --project NAME attachment ls <task-id>` to read metadata, and `agboard --project NAME attachment get <task-id> <attachment-id> --output PATH` to retrieve bytes. Snapshot payloads contain attachment metadata only; progress and hook payloads omit attachments. Image bytes are returned only by `get`. Draft tasks, invalid or oversized image files, and tasks outside the named project are rejected. Retrieval never overwrites an existing output file.

## Install

The repository is the marketplace of both agents. Install the plugin with the commands above, then start a new Claude Code session (or run `/reload-plugins`), or, in Codex, trust the hooks with `/hooks`. The plugin is installed for your user, so it works in every folder. In a folder with no project, the Hook prints nothing and exits normally. See [Install and start](https://fooqoo.github.io/agent-board/guide/getting-started).

## The launcher

The plugin does not contain the `agboard` program, and it names no version of it. `scripts/agboard` (and `scripts/agboard.ps1` on Windows without `sh`) runs the newest published release: it reads `SHA256SUMS` of the latest GitHub Release, which names the version in its archive names, downloads `agboard-<version>-<target>.tar.gz` (or `.zip` on Windows) from the release `v<version>`, checks it against that `SHA256SUMS`, and installs it into `${XDG_DATA_HOME:-~/.local/share}/agboard/bin/<version>/`, or `%LOCALAPPDATA%\agboard\bin\<version>\` on Windows. The file `version` beside `bin/` names the version to run. The folder is outside the data folder, because a sandboxed agent may write the data folder while hooks run outside the sandbox.

- The first command downloads the program. After that, the session-start Hook looks for a newer release once a day and moves to it only after its checksum matched; the other Hooks and commands never use the network.

- Targets: `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, and `x86_64-pc-windows-msvc` (Windows on ARM runs it emulated). Linux on ARM64 is not supported.
- A failed download is written to `fetch.log` in that folder. The session-start Hook tries again at most every 30 minutes; until then every other Hook does nothing.
- After a download or a check, other versions older than 14 days are deleted.
- Hooks and Skills call the launcher, never `agboard` from `PATH`. `agboard` is not put on `PATH`; when the agent shows the user a command, it writes it with the launcher's full path. With `AGBOARD_LAUNCHER` set by the launcher, `agboard skills` adds that note to the instructions it prints.
- The session-start Hook writes `agboard` at the top of the programs folder: a script that runs the launcher from a path that stays the same when the plugin is updated. `AGBOARD_LAUNCHER` names it once it exists.
- In a Codex session, the session-start Hook also writes `${CODEX_HOME:-~/.codex}/rules/agboard.rules`, a `prefix_rule` that lets Codex run `sh` with that path or with this launcher without asking. It replaces only a file whose first line says the plugin wrote it; delete the first two lines to keep your own version.
- For development only: `AGBOARD_BIN` runs a local build instead, and `AGBOARD_RELEASE_URL` points the download at another location (the checksum must still match).

| Path | What it is |
| --- | --- |
| `.agents/plugins/marketplace.json` | The Codex marketplace catalog, at the repository root |
| `.claude-plugin/marketplace.json` | The Claude Code marketplace catalog, at the repository root |
| `plugins/agboard/.codex-plugin/plugin.json` | The Codex plugin manifest |
| `plugins/agboard/.claude-plugin/plugin.json` | The Claude Code plugin manifest |
| `plugins/agboard/scripts/agboard`, `scripts/lib.sh` | The launcher: download, checksum, and run the newest release |
| `plugins/agboard/scripts/session-start` | The session-start Hook: download when missing or once a day a newer release, then the first Lamp event |
| `plugins/agboard/scripts/agboard.ps1` | The launcher for Windows without `sh` |
| `plugins/agboard/skills/agboard/SKILL.md` | A thin entry for the Skill, shared by both agents; the instructions themselves come from `agboard skills` |
| `plugins/agboard/skills/return/`, `skills/reverse-spec/` | Thin entries for the `return` and `reverse-spec` Skills; their instructions come from `agboard skills return` and `agboard skills reverse-spec` |
| `plugins/agboard/skills/remote/` | The Skill that gives the phone address and passcode, shared by both agents |
| `plugins/agboard/skills/board/` | The Skill that opens or stops the board and runs `agboard setup` for folder access |
| `plugins/agboard/hooks/codex.json`, `hooks/claude.json` | The Hook of each agent |

## Let the agents edit the shared files

`/agboard:board access` runs `agboard setup --agent claude|codex|all`, first with `--dry-run` and then, when the user agrees, with `--yes`. Setup creates the data folder and adds it to Claude Code's `permissions.additionalDirectories` or to Codex's `sandbox_workspace_write.writable_roots`; with another Codex sandbox mode it shows the step to take by hand. It changes nothing else.

## Trust hooks

Codex runs a plugin's hook only after you trust it, and the trust is tied to the hook's content: review and trust the Agent Board hooks with `/hooks` in Codex after you install the plugin and after every update of the plugin; a new release of the program does not change the hooks. In Claude Code, review them with `/hooks` after you start a new session. Check the project binding from the working folder with `agboard progress --json`.

## Update the plugin

The program updates itself: a new session moves to the newest release within a day. The plugin changes rarely, and only then do you update it with the agent's plugin command:

```sh
# Claude Code
claude plugin marketplace update agboard
claude plugin update agboard@agboard

# Codex, then trust the hooks again with /hooks
codex plugin marketplace upgrade agboard
codex plugin add agboard@agboard
```

## Rules for agents on the shared files

The project folder holds plain files that the CLI and the browser read. Agents may read them at any time. Agents may edit only these, and only as the folder's README allows:

- A task's `TASK.md`, to record its plan and verification results in the body and to set its completion conditions (`done`) in the frontmatter. Operation history is recorded by the CLI; do not write a chronological log in the body. Never edit the `TASK.md` of a draft task: a person's draft (`"draft": "human"`) waits until the user finalizes it, and a Backlog task is changed only with `edit` until a person sends it to Todo.
- An epic's `EPIC.md`.

Use the `agboard` CLI for every change to a task, an epic, or a project. Never delete a task folder or an epic folder: ask a person to delete a task or an epic with the CLI. Do not put a machine-specific absolute path into a shared file.

Keep your own settings. The plugin brings its own Hook, so your settings files keep your other hooks. `agboard setup` changes user-level agent settings only to add the data folder. Do not copy the launcher's absolute path, or any other machine-specific path, into a shared file.

Done tasks are read-only for agents and do not return to progress unless a user reopens them.

## Claude Code

Every command goes through the launcher, `sh "${CLAUDE_PLUGIN_ROOT}/scripts/agboard" …`, written so that it also runs `scripts/agboard.ps1` in PowerShell on Windows. `hooks/claude.json` registers `scripts/session-start claude` as an asynchronous `SessionStart` hook with a 180-second timeout. It registers `agboard hook --agent claude` for:

- `SessionStart` (startup, resume, clear, compact): the first progress table and the table after compaction.
- `PostToolUse`: a fresh progress table after each tool, when the board changed or a reminder is due.
- `PostToolUseFailure`: the same after a failed tool.

It registers `agboard lamp hook --agent claude` as an asynchronous hook for `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PermissionRequest`, `PermissionDenied`, `Notification`, `Elicitation`, `SubagentStart`, `SubagentStop`, `Stop`, `StopFailure`, `Interrupt`, and `SessionEnd`.

Inspect `/hooks` and review the fixed commands. The `agboard` Skill does not register hooks itself.

## Codex CLI and Codex App

Every command goes through the launcher, with `command` for `sh` and `commandWindows` for PowerShell. `hooks/codex.json` registers `scripts/session-start codex` as an asynchronous `SessionStart` hook with a 180-second timeout, and `agboard hook --agent codex` for `SessionStart` (startup, resume, clear, compact) and `PostToolUse`. Both handlers set `additionalContextLimit` to `0`, leaving the 256 KiB check in `agboard` as the limit on additional context. It registers `agboard lamp hook --agent codex` for `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PermissionRequest`, `SubagentStart`, `SubagentStop`, `Stop`, `Interrupt`, and `SessionEnd`.

## After renaming a project

A rename keeps the project's ID and its folder bindings. If you explicitly pass `--project`, use the new name. A project created later with the former name is a different project.

## Asking the user and the local server

The board takes no questions. Ask the user in the chat. The progress Hook starts the local server in the background when none runs, without waiting, so automatic Done works while an agent only edits files. After `agboard stop`, the Hook does not start it until a command that needs it or `agboard serve` does. Set `AGBOARD_AUTOSTART=0` to turn this off.

## Verification status

The repository tests exercise the hook payloads with a real local server and temporary data. They do not prove that a particular Claude Code or Codex installation trusted the hook or delivered the entire context to a model. Complete the in-session check for your installed agent after reviewing the hook in `/hooks`. The Codex App cannot be checked automatically; verify it by hand.
