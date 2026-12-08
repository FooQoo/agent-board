<div align="center">

<img src="web/public/logo.png" alt="Agent Board logo" width="120">

# Agent Board

[![CI](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml/badge.svg)](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml) [![codecov](https://codecov.io/gh/FooQoo/agent-board/graph/badge.svg)](https://codecov.io/gh/FooQoo/agent-board)

**Big work moves on without you driving it.**

Agent Board lets you hand off substantial work to Codex or Claude Code, from plan to verification, when you’re building a product on your own. Agent Board starts the agent for you, keeps the plan and its progress on the board, and brings the questions that need your decision to Messages. You watch, and step in only when you want to.

```sh
brew install fooqoo/tap/agboard
```

[日本語](README.ja.md) · [Try the demo](https://fooqoo.github.io/agent-board/demo/) · [Usage guide](https://fooqoo.github.io/agent-board/guide/) · [Contributing](CONTRIBUTING.md) · [GitHub repository](https://github.com/FooQoo/agent-board)

![Local only](https://img.shields.io/badge/data-local%20only-1f6feb)
![Plain files](https://img.shields.io/badge/storage-plain%20files-1f6feb)
![macOS 15+, Windows, Linux](https://img.shields.io/badge/platform-macOS%2015%2B%20%7C%20Windows%20%7C%20Linux-1f6feb)

<img src="docs/images/board.png" alt="Current desktop board with a question on its task, acceptance counts, and four detail tabs" width="860">

</div>

## What is Agent Board?

An AI agent can take on big work, but a long job still needs someone to drive it. The agent wanders, stops, or calls the work done too early, and you end up writing the plan, starting each session, catching the question buried in the log, explaining the work again in the next session, and checking at the end that it is really done.

Agent Board gives the agent the project management it lacks, so the work moves on without you driving it. It starts Claude Code or Codex for you, runs each session under the rules of the board, and keeps four things that agent and person both read and write:

- **A plan in order.** The goal is broken into epics and tasks, and the progress table tells the agent what can move next.
- **A definition of done.** Each task has acceptance conditions and a plan of the results it will deliver, both set before the work starts. A task is complete when the planned results have arrived.
- **Questions for you.** When your intent is unclear, your preference decides, an action cannot be undone, or the work grows, the agent stops and asks instead of deciding alone.
- **A record.** History, results, and the run log keep what the agent did and decided, so the next session or agent starts from there.

It is built for people building a product alone with Codex or Claude Code. Everything lives in plain files on your machine, with no account or hosted service.

```mermaid
flowchart LR
    B["Agent Board starts the session"] --> A["AI agent"]
    A -- "agboard CLI + hooks" --> M[("Work model: plain files")]
    U["You: board, phone, chat, CLI"] --> M
    U -- "Ask AI" --> B
```

To see it for yourself, [try the demo](https://fooqoo.github.io/agent-board/demo/) in your browser, with nothing to install. It walks you through the first-run guide on sample data, and reloading the page starts it over.

## How delegation works

1. **Ask AI to plan.** Choose **Ask AI** on the board and tell the agent what you want, in plain words. The board starts a planning session for the request.
2. **It plans.** The agent puts an epic and its tasks in Backlog, each task with acceptance conditions and the results it will deliver, and asks the questions it cannot settle itself.
3. **Start it.** Move the plan from Backlog to Todo, then run it: **Run now** on a card, or **Run epic** for a whole epic. The board starts the agent and connects its session itself, so there is nothing to connect by hand. Until you send the plan to Todo, the agent leaves it alone. When you ask for the work itself rather than a plan, the tasks go straight to Todo.
4. **You answer on the way.** The agent works through the tasks, and stops for you only when your intent is unclear, your preference decides it, an action cannot be undone, or the work grows beyond what you asked.
5. **You receive the result.** When the agent has delivered the results it planned for a task, and every acceptance condition is verified, the task moves to Done by itself, and what was done and decided stays in its history and results. If a run stops, the board shows why, and resumes it or hands it to another agent when it can.

You take part in two ways. When the agent stops to ask, you answer wherever is easiest, and the answer is recorded once (human in the loop). While it works, you can watch, read the run log, send a note to the running agent, stop the run, move a card back, check a condition, or rewrite a plan, and the agent follows the change (human on the loop). See [The work model](https://fooqoo.github.io/agent-board/guide/work-model) and the [Quickstart](https://fooqoo.github.io/agent-board/guide/quickstart).

## The board and Messages

Agent Board has two main screens: the board and Messages. Watch the work on the board and answer the agent in Messages. With these two, the project moves on.

- **The board.** The plan and the work sit in the Backlog, Todo, Doing, and Done lanes. You see at a glance how far it has come and which task is stuck, and you can step in on a card without stopping the agent. [Using the board](https://fooqoo.github.io/agent-board/guide/watch/board)
- **Ask AI.** One request screen for everything you tell the agent: a new plan, a note to a running card, an answer to its question, or a stop. The board delivers it the way that fits the card's state. [Editing and image attachments](https://fooqoo.github.io/agent-board/guide/watch/editing)
- **The run log.** Follow what a running agent says and does as it happens, and read the same log for a finished card. [Using the board](https://fooqoo.github.io/agent-board/guide/watch/board)
- **Messages.** The agent's questions and your requests gather in one place. Pick an option to answer, and the agent takes your answer and carries on. [Decisions](https://fooqoo.github.io/agent-board/guide/delegate/decisions)
- **Epics and progress.** An epic holds the plan and the order of its tasks, and one epic runs as one agent session. The progress table returns the work that can move next. [Epics and progress](https://fooqoo.github.io/agent-board/guide/watch/epics)
- **Check from anywhere.** Away from your desk, open the board and Messages on your phone or tablet with remote access, watch the work, and answer the agent. [Remote access](https://fooqoo.github.io/agent-board/guide/watch/remote-access)
- **Project docs.** Open the design notes and specs in your project's `docs/` folder right from the board. [Project docs](https://fooqoo.github.io/agent-board/guide/watch/docs)

You can also manage the board from a chat you opened yourself: the `/orchestrate` skill asks you to approve that chat, and once you do, it can run, stop, assign, and send cards for you. Work you did in an ordinary chat goes onto its card with one sentence, such as "return this to #42". The `agboard` command is what the agent and your scripts use. Plans and results are Markdown files on your machine (`EPIC.md` and `TASK.md`), with acceptance conditions and history in the frontmatter.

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

`setup` creates the data folder and asks which agents you use (Codex, Claude Code, or both). It shows the plan, and after you answer `y` it installs the Agent Board plugin (the Skill and the Hook) with each agent's own plugin command, lets the agents use the shared folder, and, for Codex, trusts the plugin's hooks. It works in any folder and needs no project. `project create` binds the current folder to a project; for an existing project, run `agboard project bind "My project"`. See [Working with agents](https://fooqoo.github.io/agent-board/guide/delegate/agents#set-up-your-agents).

## Start

```sh
agboard serve
```

Open [http://127.0.0.1:7420/](http://127.0.0.1:7420/), select your project, choose **Settings** → **Agents** to pick the tool of your agent (Codex or Claude Code), and choose **Ask AI**. The board starts and supervises the agent sessions, so keep the server running while they work, for example with `agboard serve -d`. A server that a command or the agent hook started in the background stops by itself after 30 minutes without use. A server started this way opens the project's board in your browser unless a board tab is already open, and `agboard open` opens it at any time. Most board commands use `--project NAME`; `agboard progress` and hooks resolve the project from the current folder unless explicitly overridden.

To check progress and answer questions from your phone, open **Settings** → **Remote connection** and connect with ngrok (your ngrok authtoken) or Tailscale (a private address on your own Tailscale network). The phone has to enter a 4-digit passcode that the board shows on your computer and that changes each time the connection starts; the full board stays on your computer. You can also start it with `NGROK_AUTHTOKEN` set and `agboard serve --monitor ngrok`, which prints the passcode. A 4-digit passcode is weaker than an account sign-in, so keep the address private; the [remote access guide](https://fooqoo.github.io/agent-board/guide/watch/remote-access) explains the limits.

## Update

Update the command. The Agent Board plugin follows it:

```sh
brew upgrade fooqoo/tap/agboard
```

On Windows and Linux, download the new release, check it against its `SHA256SUMS`, and replace the command after `agboard stop`.

The plugin updates itself: when a new agent session starts and the plugin differs from the one your `agboard` ships, it is reinstalled in the background and applies from the next session. Run `agboard update` yourself only when the automatic update could not finish, for example when Codex has to trust a changed hook definition, or to repair the plugin. It shows what will change and asks before it runs; `agboard update --yes` answers the question in advance. Restart `agboard serve` after an upgrade.

## Feature stages

Agent Board mixes generally available (GA) features and features in public preview. Notifications and Summary are in public preview and may change. GA is not a promise that nothing changes or that nothing is broken. See [Feature stages](https://fooqoo.github.io/agent-board/guide/feature-stages).

## License

Agent Board is licensed under the [MIT License](LICENSE).
Bundled third-party components retain their respective licenses;
see [Third-party notices](THIRD_PARTY_NOTICES.txt).

## Documentation

- [Usage guide](https://fooqoo.github.io/agent-board/guide/) — browser operations, CLI examples, agent workflow, shared files, and backups.
- [Remote access](https://fooqoo.github.io/agent-board/guide/watch/remote-access) — connect a phone with ngrok or Tailscale and a passcode, what the monitor shows, and how to check it.
- [Releases](https://github.com/FooQoo/agent-board/releases) — what each published version changes.
- [The Agent Board plugin](plugins/agboard/README.md) — what `setup` installs for Claude Code and Codex, and how the hooks work.
- [Contributing](CONTRIBUTING.md) — development and verification.
