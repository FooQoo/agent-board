---
title: Moving from agpj
---

# Moving from agpj

Agent Board was called Agent Project until version 2.0.0, and its command was `agpj`. The product is Agent Board again, and its command is `agboard`. Version 3.0.0 reads only the new names, and it does not move your old data for you. This page lists what to move by hand, once.

If you never installed `agpj`, you have nothing to move: follow [Getting started](../getting-started.md) instead.

## Before you start

1. Stop the board and the agent sessions that use it. Run `agpj stop`, and close the Claude Code and Codex sessions that work on a project.
2. Keep a copy of the data folder if you want a way back: `cp -R ~/.agent-project ~/.agent-project-backup`.

## Move the command

1. Remove the old command and install the new one:

   ```sh
   brew uninstall agpj
   brew install fooqoo/tap/agboard
   agboard --version
   ```

   `agpj` stays at version 2.0.0 and is not updated.
2. In your shell profile, rename the variables that start with `AGPJ_` so that they start with `AGBOARD_`, for example `AGPJ_HOME` to `AGBOARD_HOME`. Open a new shell afterward.

## Move the data

1. If a folder `~/.agent-board` already exists from version 1, move it out of the way first, because `mv` would put the new folder inside it:

   ```sh
   mv ~/.agent-board ~/.agent-board-v1
   ```

2. Move the data folder:

   ```sh
   mv ~/.agent-project ~/.agent-board
   ```

   If you keep the data somewhere else with `AGPJ_HOME`, set `AGBOARD_HOME` to that folder instead and skip the move.
3. In `~/.agent-board/shared/workspace.json`, change `"format": "agpj-files"` to `"format": "agboard-files"`. A folder that still says `agpj-files` is reported as invalid and left untouched.
4. Rename the database file `~/.agent-board/rap.db` to `~/.agent-board/agboard.db`. If you want to keep the logs of finished runs, rename the folder `~/.agent-board/rap-logs` to `agboard-logs` as well.
5. If you use the generated blocks of release documents, change the marks `<!-- agpj:generated:start -->` and `<!-- agpj:generated:end -->` to `<!-- agboard:generated:start -->` and `<!-- agboard:generated:end -->`.

Then check the result with `agboard progress`. Your projects and cards should be there.

## Move the plugin and the agent settings

1. Remove the old plugin, `agent-project@agent-project`, with each agent's own plugin command, then install the new one:

   ```sh
   agboard setup
   ```

   The plugin is `agboard@agboard` and its Skills are `/agboard:agboard`, `/agboard:remote`, and `/agboard:orchestrate`.
2. Codex asks you to trust the new hooks again. `agboard setup` offers to do it for you.
3. Change the permission rules that named the old command. In Claude Code, `Bash(agpj:*)` becomes `Bash(agboard:*)`. For Codex, remove `~/.codex/rules/agpj.rules`; `agboard setup` writes `~/.codex/rules/agboard.rules`.

## Move remote access

The cookie and keychain names changed, so your phone and your saved ngrok token do not carry over:

1. Open the board on your phone and sign in again with the passcode.
2. Save the ngrok token again in **Settings** → **Remote connection**.
3. Add the app to the Home Screen again. The old icon opens the old name.

## Move your repositories

A clone that points at the old repository name keeps working through GitHub's redirect, but you can point it at the new one:

```sh
git remote set-url origin https://github.com/FooQoo/agent-board.git
```
