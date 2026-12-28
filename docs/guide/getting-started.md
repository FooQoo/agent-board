---
title: Install and start
---

# Install and start

By the end of this page, the Agent Board plugin is installed in Claude Code or Codex, your working folder has a project, and the board is open in your browser. Then continue with the [Quickstart](./quickstart).

The steps are: install the plugin, create or bind a project, and open the board.

## Before you begin

- Claude Code or Codex on one of these computers:
  - A Mac running macOS 15 or later, with Apple Silicon or an Intel processor.
  - A 64-bit Windows PC with an x86-64 (Intel or AMD) processor. Windows on ARM runs the x86-64 build emulated.
  - A Linux computer with an x86-64 processor and glibc 2.35 or later, such as Ubuntu 22.04 or later and Debian 12 or later.

  Linux on ARM64 is not supported.
- A network connection to GitHub for the first session.

You do not build or download anything by hand, and you do not need Rust, Node.js, pnpm, or Homebrew. To build from source, see [Set up and run](../dev/getting-started/setup).

## Install the plugin

Agent Board comes as a plugin for Claude Code and Codex. The plugin holds the Skills and the hooks, and it downloads the newest `agboard` program the first time it needs it.

### Claude Code

1. Add the marketplace and install the plugin, in a terminal:

   ```sh
   claude plugin marketplace add FooQoo/agent-board
   claude plugin install agboard@agboard
   ```

   Inside Claude Code, `/plugin marketplace add FooQoo/agent-board` and `/plugin install agboard@agboard` do the same.
2. Start a new session, or run `/reload-plugins` in the open ones.

### Codex

1. Add the marketplace and install the plugin, in a terminal:

   ```sh
   codex plugin marketplace add FooQoo/agent-board
   codex plugin add agboard@agboard
   ```

2. Run `/hooks` in Codex and trust the hooks of Agent Board. Codex runs a plugin's hooks only after that. It asks again whenever the plugin's files change, which is rare: a new release of the program does not change them.

### What happens at the first session

When a session starts, the plugin downloads the `agboard` program for your computer from the newest GitHub Release, in the background, and checks it against the release's `SHA256SUMS`. A program that does not match is not used. Your session does not wait for it; until the download is done, the hooks do nothing, so the first session may get no progress table. After that, a new session looks for a newer release once a day and moves to it after checking it; nothing else needs the network.

The program is kept outside the board's data folder: in `~/.local/share/agboard` on macOS and Linux (or `$XDG_DATA_HOME/agboard`), and in `%LOCALAPPDATA%\agboard` on Windows. On a Mac it is signed with a Developer ID certificate and notarized by Apple.

If you installed `agboard` with Homebrew before, remove it with `brew uninstall agboard`; the plugin does not use it.

## Run `agboard` commands

`agboard` is not put on your `PATH`. The agent runs it through the plugin's launcher, and when it shows you a command to run yourself, it writes it with the launcher's full path, such as `sh "<plugin folder>/scripts/agboard" project create "My project"`. The examples in this guide write the command as `agboard`; run them that way, or ask the agent for the exact command.

## Create or bind a project

A project belongs to the folder it is bound to, and its subfolders use the same project. You do this once for each folder. Open Claude Code or Codex in the folder you work in and ask, for example "set up Agent Board for this folder". The agent shows you the command to run in your terminal:

```sh
agboard project create "My project"
```

`project create` makes the project and binds the current folder to it. If the project already exists, bind this folder to it instead:

```sh
agboard project bind "My project"
```

For renaming projects and registering other folders, see [Data and backups](./operations/data#projects-and-folders).

## Let the agents edit the shared files

The agents keep their plans in the board's shared folder, outside your working folder. To let them edit those files without asking each time, run `/agboard:board access` in Claude Code (`$board access` in Codex). It shows the change to the agent's user settings and makes it only when you agree. See [Set up your agents](./delegate/agents#set-up-your-agents).

## Open the board

Run `/agboard:board` in Claude Code, or say "open Agent Board". It starts the local server when none runs and opens the project's board in your browser at an address such as [http://127.0.0.1:7420/](http://127.0.0.1:7420/).

You do not have to keep a server running yourself: when none is running, a session or a command that needs it starts one in the background, and that server stops by itself after 30 minutes without use. Tasks move to Done automatically only while a server runs. `/agboard:board stop` stops it.

Now ask for work in the chat; the [Quickstart](./quickstart) shows how.

![Agent Board in the browser with a project selected, showing tasks in the lanes](../images/board.png){.screenshot}

The board opens with the selected project in the header. Tasks sit in the Backlog, Todo, Doing, and Done lanes.

Most commands name the project explicitly with `--project NAME`. The examples in this guide use `My project`; replace it with your project's name, and use the task IDs that the CLI returns.

## Update

Update the plugin; it brings the matching `agboard` program with it.

```sh
claude plugin marketplace update agboard
claude plugin update agboard@agboard
```

In Codex:

```sh
codex plugin marketplace upgrade agboard
codex plugin add agboard@agboard
```

Then run `/hooks` in Codex and trust the Agent Board hooks again. The new plugin applies from the next session, and it downloads its program at that session's start. The agent's instructions for Agent Board come from the program itself, so they always match it.

A running server keeps the version it started with until it stops. Stop it with `/agboard:board stop` to use the new version at once. Open boards reload themselves once the server is back, after you finish any edit in progress. The server never runs your agents, so restarting it does not interrupt them.

## Uninstall

1. Stop the board with `/agboard:board stop`.
2. Remove the plugin: `claude plugin uninstall agboard@agboard`, or `codex plugin remove agboard@agboard`.
3. Delete the program folder: `~/.local/share/agboard` on macOS and Linux, `%LOCALAPPDATA%\agboard` on Windows.

Your boards stay in `~/.agent-board` until you delete that folder yourself; see [Data and backups](./operations/data).

## Next

- [Quickstart](./quickstart): ask an agent for your first piece of work and watch it reach Done.
- [Working with agents](./delegate/agents): what the plugin does, and how agents work on the board.
- [Feature stages](./feature-stages): which features are generally available and which are in public preview.
