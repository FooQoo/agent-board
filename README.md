<div align="center">

<img src="web/public/logo.png" alt="Agent Board logo" width="120">

# Agent Board

[![CI](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml/badge.svg)](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml) [![codecov](https://codecov.io/gh/FooQoo/agent-board/graph/badge.svg)](https://codecov.io/gh/FooQoo/agent-board)

**Big work stays on track, while your agent does it.**

Agent Board is a local task board you share with Codex or Claude Code when you build a product on your own. Ask the agent in its chat as usual; it plans the work as tasks, reports as it goes, and records what it delivered. You see the plan and its progress on the board, and the Lamp shows which chats are waiting for you.

```sh
claude plugin marketplace add FooQoo/agent-board
claude plugin install agboard@agboard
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
- **What is going on now.** Each task sits in a lane (Backlog, Todo, Doing, Done), and a task in Doing is being worked on.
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
3. **The agent works and reports.** It moves a task to Doing, writes down its decisions, and records results. About every 30 minutes the plugin reminds it to take stock of the tasks in progress. When it needs you, it asks in its chat.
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

Agent Board comes as a plugin for Claude Code and Codex. It runs on macOS 15 or later (Apple Silicon and Intel), on Windows (x86-64; Windows on ARM runs it emulated), and on Linux (x86-64, glibc 2.35 or later, such as Ubuntu 22.04 or later and Debian 12 or later). Linux on ARM64 is not supported. You do not need Rust or Node.js, and you do not download or build anything by hand.

**Claude Code.** Add the marketplace and install the plugin, then start a new session (or run `/reload-plugins`):

```sh
claude plugin marketplace add FooQoo/agent-board
claude plugin install agboard@agboard
```

**Codex.** Add the marketplace and install the plugin, then run `/hooks` in Codex and trust the Agent Board hooks:

```sh
codex plugin marketplace add FooQoo/agent-board
codex plugin add agboard@agboard
```

At the first session, the plugin downloads the newest `agboard` program from the [GitHub Releases](https://github.com/FooQoo/agent-board/releases), checks it against `SHA256SUMS`, and keeps it in `~/.local/share/agboard` (`%LOCALAPPDATA%\agboard` on Windows). `agboard` is not put on your `PATH`: the agent runs it through the plugin, and shows you the full command when you need to run one yourself. The [install guide](https://fooqoo.github.io/agent-board/guide/getting-started) has every step.

To build from source, see the [developer guide](https://fooqoo.github.io/agent-board/dev/getting-started/setup).

## Set up

Open Claude Code or Codex in your working folder and:

1. Ask the agent to set up Agent Board for the folder. It gives you the command that creates a project and binds the folder to it (`agboard project create "My project"`, or `agboard project bind "My project"` for an existing project).
2. Run `/agboard:board access` (`$board access` in Codex). It lets the agent edit the board's shared files without asking each time, after it shows you the change to the agent's settings and you agree.

See [Working with agents](https://fooqoo.github.io/agent-board/guide/delegate/agents#set-up-your-agents).

## Start

Run `/agboard:board` in the chat, or say "open Agent Board". It opens the project's board in your browser, at an address such as [http://127.0.0.1:7420/](http://127.0.0.1:7420/). Then ask for work in the chat. You do not have to keep a server running yourself: when none is running, a session or a command that needs it starts one in the background, and it stops by itself after 30 minutes without use. Tasks move to Done automatically only while a server runs. Most board commands use `--project NAME`; `agboard progress` and hooks resolve the project from the current folder unless explicitly overridden.

To check the board from your phone, open **Settings** → **Remote connection** and connect with Tailscale (a private address on your own Tailscale network), or run `agboard setup remote`. The phone has to enter a 4-digit passcode that the board shows on your computer and that changes each time the connection starts. A 4-digit passcode is weaker than an account sign-in, so keep the address private; the [remote access guide](https://fooqoo.github.io/agent-board/guide/watch/remote-access) explains the limits.

## Update

The `agboard` program updates itself: once a day, a new session looks for a newer release and moves to it after checking it. Stop a running server with `/agboard:board stop` to use the new version at once.

The plugin itself changes rarely. When a release says so, update it:

```sh
claude plugin marketplace update agboard
claude plugin update agboard@agboard
```

In Codex, run `codex plugin marketplace upgrade agboard` and `codex plugin add agboard@agboard`, then trust the updated hooks with `/hooks`.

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
- [The Agent Board plugin](plugins/agboard/README.md) — what it adds to Claude Code and Codex, and how the hooks work.
- [Contributing](CONTRIBUTING.md) — development and verification.
