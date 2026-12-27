<div align="center">

<img src="web/public/logo.png" alt="Agent Board logo" width="120">

# Agent Board

[![CI](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml/badge.svg)](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml) [![codecov](https://codecov.io/gh/FooQoo/agent-board/graph/badge.svg)](https://codecov.io/gh/FooQoo/agent-board)

**Big work stays on track, while your agent does it.**

Agent Board is a local task board you share with Codex or Claude Code when you build a product on your own. Ask the agent in its chat as usual; it plans the work as tasks, reports as it goes, and records what it delivered. You see the plan and its progress on the board, and the Lamp shows which chats are waiting for you.

```sh
brew install fooqoo/tap/agboard
```

[日本語](README.ja.md) · [Try the demo](https://fooqoo.github.io/agent-board/demo/) · [Usage guide](https://fooqoo.github.io/agent-board/guide/) · [Contributing](CONTRIBUTING.md) · [GitHub repository](https://github.com/FooQoo/agent-board)

![Local only](https://img.shields.io/badge/data-local%20only-1f6feb)
![macOS 15+, Windows, Linux](https://img.shields.io/badge/platform-macOS%2015%2B%20%7C%20Windows%20%7C%20Linux-1f6feb)

<img src="docs/images/board.png" alt="Desktop board with tasks in the lanes, acceptance counts, and the detail panel" width="860">

</div>

## What is Agent Board?

An AI agent can take on big work, but the plan, the progress, and what was decided live only in the chat. The agent may stop, wander, or call the work done too early, a new session starts without the context, and with several chats open you lose track of which one is waiting for you.

Agent Board keeps that outside the chat. The board never starts, stops, or supervises an agent: the agent reads the board with the `agboard` command and reports on it. The board keeps four things that agent and person both read:

- **A plan in order.** The goal is broken into epics and tasks, and the progress table tells the agent what can move next.
- **A definition of done.** Each task has acceptance conditions and planned results, set before the work starts. A task moves to Done by itself once the planned results have arrived and every condition is checked.
- **What is going on now.** Each task sits in a lane (Backlog, Todo, Doing, Done) and shows the run state the agent last reported.
- **A record.** History and results keep what the agent did and decided, so the next session starts from there.

It is built for people building a product alone with Codex or Claude Code. Everything stays on your machine, with no account or hosted service.

```mermaid
flowchart LR
    U["You: ask in the chat"] --> A["Agent in your chat"]
    A -- "agboard CLI" --> B[("Board")]
    B -- "progress table (Hook)" --> A
    B --> W["You: board, Lamp, phone"]
```

To see it for yourself, [try the demo](https://fooqoo.github.io/agent-board/demo/) in your browser, on sample data, with nothing to install.

## How it goes

1. **Ask in the chat.** Open Claude Code or Codex in your project folder and ask for what you want, in your own words.
2. **The agent plans.** It puts an epic and its tasks on the board, each with acceptance conditions. A request for the plan only waits in the Backlog until you send it to Todo or tell the agent to start.
3. **The agent works and reports.** It moves a task to Doing, reports Running, writes down its decisions, and records results. About every 30 minutes the plugin reminds it to take stock of the tasks in progress. When it needs you, it asks in its chat.
4. **You receive the result.** When the planned results of a task have arrived and every condition is checked, the task moves to Done by itself, and its history and results stay.

See [The work model](https://fooqoo.github.io/agent-board/guide/work-model) and the [Quickstart](https://fooqoo.github.io/agent-board/guide/quickstart).

## What you see

- **The board.** The plan and the work sit in the Backlog, Todo, Doing, and Done lanes. You see at a glance how far it has come, and you can move a card, check a condition, or rewrite a plan. [Using the board](https://fooqoo.github.io/agent-board/guide/watch/board)
- **The Lamp.** One card for each Claude Code and Codex chat on your computer: yellow when it waits for you, green when it is done, dark blue while it works. [Lamp](https://fooqoo.github.io/agent-board/guide/watch/lamp)
- **Epics and progress.** An epic holds the plan and the order of its tasks. The progress table returns the work that can move next. [Epics and progress](https://fooqoo.github.io/agent-board/guide/watch/epics)
- **Check from anywhere.** Away from your desk, open the board and the Lamp on your phone or tablet with remote access. [Remote access](https://fooqoo.github.io/agent-board/guide/watch/remote-access)
- **Project docs.** Open the design notes and specs in your project's `docs/` folder right from the board. [Project docs](https://fooqoo.github.io/agent-board/guide/watch/docs)

Work you did in an ordinary chat goes onto its card with one sentence, such as "return this to #42". The `agboard` command is what the agent and your scripts use. Plans are Markdown files on your machine (`EPIC.md` and `TASK.md`), with acceptance conditions and history in the frontmatter.

See the [usage guide](https://fooqoo.github.io/agent-board/guide/) for editing, attachments, archiving, and settings.

<details>
<summary>Epic progress and mobile drawer screenshots</summary>

<img src="docs/images/epic.png" alt="Epic editor with a scrollable task progress panel and a full-height Markdown plan" width="860">

<img src="docs/images/mobile.png" alt="Mobile bottom drawer with Body, Conditions, History, and Epic tabs" width="300">

</details>

## Install

Agent Board runs on macOS 15 or later (Apple Silicon and Intel), on Windows (x86-64), and on Linux (x86-64, glibc 2.35 or later, such as Ubuntu 22.04 or later and Debian 12 or later). ARM64 builds for Windows and Linux are not provided. You do not need Rust or Node.js, and you do not build anything.

**macOS.** Install it with [Homebrew](https://brew.sh):

```sh
brew install fooqoo/tap/agboard
agboard --version
```

Homebrew has its own requirements, such as the Command Line Tools on some Macs; see its documentation.

**Windows and Linux.** Download `agboard-<version>-x86_64-pc-windows-msvc.zip` or `agboard-<version>-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS` from the [GitHub Releases page](https://github.com/FooQoo/agent-board/releases), check the SHA-256 of the file against `SHA256SUMS`, unpack it, and put `agboard.exe` or `agboard` on your `PATH`:

```sh
# Linux
sha256sum -c --ignore-missing SHA256SUMS
tar -xzf agboard-<version>-x86_64-unknown-linux-gnu.tar.gz
install -D -m 755 agboard ~/.local/bin/agboard
```

```powershell
# Windows (PowerShell)
(Get-FileHash .\agboard-<version>-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
Unblock-File .\agboard-<version>-x86_64-pc-windows-msvc.zip
Expand-Archive .\agboard-<version>-x86_64-pc-windows-msvc.zip -DestinationPath "$env:LOCALAPPDATA\Programs\agboard"
```

The Windows build is not signed with a code-signing certificate, so Windows may show "Windows protected your PC" or "Unknown publisher". Run it only after you confirm that the file came from the official GitHub Release and that its checksum matches `SHA256SUMS`. The [install guide](https://fooqoo.github.io/agent-board/guide/getting-started#windows-and-linux) has every step, including adding the folder to your `PATH`, and [Troubleshooting](https://fooqoo.github.io/agent-board/guide/operations/troubleshooting#windows-warns-about-agboard) explains the warning.

To build from source, see the [developer guide](https://fooqoo.github.io/agent-board/dev/getting-started/setup).

## Set up

Set up your agents once, then create a project for your working folder:

```sh
agboard setup
cd my-project
agboard project create "My project"
```

`setup` creates the data folder and asks which agents you use (Codex, Claude Code, or both). It shows the plan, and after you answer `y` it installs the Agent Board plugin (its Skills and hooks) with each agent's own plugin command, lets the agents use the shared folder, and, for Codex, trusts the plugin's hooks. It works in any folder and needs no project. `project create` binds the current folder to a project; for an existing project, run `agboard project bind "My project"`. See [Working with agents](https://fooqoo.github.io/agent-board/guide/delegate/agents#set-up-your-agents).

## Start

```sh
agboard serve
```

Open [http://127.0.0.1:7420/](http://127.0.0.1:7420/) and select your project. Then open Claude Code or Codex in the project folder (start a new session after `setup`) and ask for work in the chat. You do not have to keep a server running yourself: when none is running, a command that needs it or the agent's Hook starts one in the background, and it stops by itself after 30 minutes without use. Tasks move to Done automatically only while a server runs. `agboard open` opens the project's board at any time. Most board commands use `--project NAME`; `agboard progress` and hooks resolve the project from the current folder unless explicitly overridden.

To check the board from your phone, open **Settings** → **Remote connection** and connect with Tailscale (a private address on your own Tailscale network), or run `agboard setup remote`. The phone has to enter a 4-digit passcode that the board shows on your computer and that changes each time the connection starts. A 4-digit passcode is weaker than an account sign-in, so keep the address private; the [remote access guide](https://fooqoo.github.io/agent-board/guide/watch/remote-access) explains the limits.

## Update

Update the command. The Agent Board plugin follows it:

```sh
brew upgrade fooqoo/tap/agboard
```

On Windows and Linux, download the new release, check it against its `SHA256SUMS`, and replace the command after `agboard stop`.

The plugin updates itself: when a new agent session starts and the plugin differs from the one your `agboard` ships, it is reinstalled in the background and applies from the next session. Run `agboard update` yourself only when the automatic update could not finish, for example when Codex has to trust a changed hook definition, or to repair the plugin. It shows what will change and asks before it runs; `agboard update --yes` answers the question in advance. Restart `agboard serve` after an upgrade.

## Feature stages

Agent Board mixes generally available (GA) features and features in public preview. Notifications and the current spec are in public preview and may change. GA is not a promise that nothing changes or that nothing is broken. See [Feature stages](https://fooqoo.github.io/agent-board/guide/feature-stages).

## License

Agent Board is licensed under the [MIT License](LICENSE).
Bundled third-party components retain their respective licenses;
see [Third-party notices](THIRD_PARTY_NOTICES.txt).

## Documentation

- [Usage guide](https://fooqoo.github.io/agent-board/guide/) — browser operations, CLI examples, agent workflow, shared files, and backups.
- [Remote access](https://fooqoo.github.io/agent-board/guide/watch/remote-access) — connect a phone with Tailscale and a passcode, and what it shows.
- [Releases](https://github.com/FooQoo/agent-board/releases) — what each published version changes.
- [The Agent Board plugin](plugins/agboard/README.md) — what `setup` installs for Claude Code and Codex, and how the hooks work.
- [Contributing](CONTRIBUTING.md) — development and verification.
