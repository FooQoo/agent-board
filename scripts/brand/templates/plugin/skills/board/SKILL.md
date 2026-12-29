---
name: board
description: Open the @@name@@ board in the browser, stop its local server, give the address for a phone, or let the agents edit the shared files. Use when the user asks for the board itself, for example "open Agent Board", "Agent Boardを開いて", "stop the board", "ボードを止めて", "let Claude edit the board files".
argument-hint: "[open | stop | phone | access]"
allowed-tools: Bash(sh *@@command@@*), PowerShell(powershell *@@command@@.ps1*)
---

`@@command@@` is not on `PATH`: the plugin runs it. Run it as `sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@"` followed by the arguments below, or, in PowerShell when there is no `sh`, as `powershell -NoProfile -ExecutionPolicy Bypass -File "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@.ps1"`. If a path still has a `$` in it, put in the absolute path of the folder two levels above this file's folder. The first run downloads the program, which can take a moment.

Do what the user asked for:

- **open** (also when nothing more is said): run `open`. It starts the local server when none runs, opens the board of the current folder's project in the browser, and prints its address. Give the user the address. When the folder has no project (`folder_unbound`), list the projects with `project ls --json`, ask which one, and run `--project "<name>" open`.
- **stop**: run `stop`. The server stops until a command or a session needs it again.
- **phone**: follow the `remote` skill of this plugin (`/@@plugin@@:remote` in Claude Code, `$remote` in Codex). It gives the phone address and passcode of a connection that is already on.
- **access**: lets the agents edit the shared files without asking each time. Run `setup --agent claude --dry-run` (or `--agent codex`, or `--agent all`, for the agent the user means), show the user the planned changes, and only when they agree run the same command with `--yes` instead of `--dry-run`. It changes the agent's user settings and nothing else; a new session loads them.

What the user asked for: $ARGUMENTS
