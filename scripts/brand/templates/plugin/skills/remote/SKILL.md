---
name: remote
description: Give the user the @@name@@ phone remote-access URL and passcode in one step. Use when the user asks for the remote access URL, the phone link, the passcode, or wants to open the board on their phone, for example "remote access URL", "phone link", "リモートアクセスのURL", "スマホで開きたい".
compatibility: Requires a running @@name@@ server whose remote connection is ready.
allowed-tools: Bash(sh *@@command@@*), PowerShell(powershell *@@command@@.ps1*)
---

# @@name@@ remote access

Hand the user the address and passcode that open the board on their phone. This skill only reads the state of a connection that already exists. It never starts the server or the connection.

`@@command@@` is not on `PATH`: the plugin runs it. Wherever a command below starts with `@@command@@`, run `sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@"` with the same arguments instead, or, in PowerShell when there is no `sh`, `powershell -NoProfile -ExecutionPolicy Bypass -File "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@.ps1"`. If a path still has a `$` in it, put in the absolute path of the folder two levels above this file's folder.

## Steps

1. Find the project of the current folder. `@@command@@ show remote` needs `--project` to give an address, so read the name from the progress table:

   ```sh
   @@command@@ progress --json
   ```

   Use `project.name`. If the user named a project, use that name instead. If the folder is not bound (`folder_unbound`), ask which project to use, or show the user the `project bind "<name>"` command, written as above, to run in their own terminal. Do not create or bind a project yourself.

2. Run:

   ```sh
   @@command@@ --project "<name>" show remote --json
   ```

3. When `status` is `ready`, reply with the `url` and the `passcode` from the JSON, as is. Add one short warning: anyone who can read this chat can open the board while the connection is up, so stop the connection when done (from the board's Settings, or `@@command@@ stop`).

## When it is not ready

`show remote` prints no address and no passcode and exits with code 1 (`remote_unavailable`) when there is nothing to hand out. Relay the reason in one or two sentences and give the matching next step:

- No server is running, or the connection is not `ready` (for example it is still starting, or its status shows a failure): ask the user to turn the connection on from the board's **Settings**, or to run the `serve --monitor tailscale` command, written as above, in their own terminal. Then offer to run this skill again.
- Ready but no public address or passcode yet: ask the user to wait a moment and try again, or restart the connection.
- Exit code 4: the project does not exist. Check the name with `@@command@@ project ls --json`.
- Exit code 2 (`invalid_argument`): the `--project` value was missing. Add it.

Never start `@@command@@ serve`, `@@command@@ serve -d`, or Tailscale yourself, and never run `@@command@@ stop` unless the user asks you to. Do not write the passcode to a file or the board.

Answer in the language the user speaks with you.
