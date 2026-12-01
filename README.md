<div align="center">

<img src="web/public/logo.png" alt="Remote Agent Project logo" width="120">

# Remote Agent Project

[![CI](https://github.com/FooQoo/remote-agent-project/actions/workflows/ci.yml/badge.svg)](https://github.com/FooQoo/remote-agent-project/actions/workflows/ci.yml) [![codecov](https://codecov.io/gh/FooQoo/remote-agent-project/graph/badge.svg)](https://codecov.io/gh/FooQoo/remote-agent-project)

**Big work moves on without you driving it.**

Remote Agent Project lets you hand off substantial work to Codex or Claude Code, from plan to verification, when you’re building a product on your own. The plan and its progress sit on the Kanban board, and the questions that need your decision arrive in Messages. With these two, the project moves without you watching over it.

Remote Agent Project (RAP, the command `agboard`) was called Agent Project before version 3.0.0.

```sh
brew install fooqoo/tap/agboard
```

[日本語](README.ja.md) · [Try the demo](https://fooqoo.github.io/remote-agent-project/demo/) · [Usage guide](https://fooqoo.github.io/remote-agent-project/guide/) · [Contributing](CONTRIBUTING.md) · [GitHub repository](https://github.com/FooQoo/remote-agent-project)

![Local only](https://img.shields.io/badge/data-local%20only-1f6feb)
![Plain files](https://img.shields.io/badge/storage-plain%20files-1f6feb)
![macOS 15+](https://img.shields.io/badge/platform-macOS%2015%2B-1f6feb)

<img src="docs/images/board.png" alt="Current desktop board with a question on its task, acceptance counts, and four detail tabs" width="860">

</div>

## What is Remote Agent Project?

An AI agent can take on big work, but a long job still needs someone to drive it. The agent wanders, stops, or calls the work done too early, and you end up writing the plan, catching the question buried in the log, explaining the work again in the next session, and checking at the end that it is really done.

Remote Agent Project gives the agent the project management it lacks, so the work moves on without you driving it. It sits alongside your agent, such as Claude Code or Codex, and does not run it. It keeps four things that agent and person both read and write:

- **A plan in order.** The goal is broken into epics and tasks, and the progress table tells the agent what can move next.
- **A definition of done.** Each task has acceptance conditions, set before the work starts.
- **Questions for you.** When your intent is unclear, your preference decides, an action cannot be undone, or the work grows, the agent stops and asks instead of deciding alone.
- **A record.** History and results keep what the agent did and decided, so the next session or agent starts from there.

It is built for people building a product alone with Codex or Claude Code. Everything lives in plain files on your machine, with no account or hosted service.

```mermaid
flowchart LR
    A["AI agent"] -- "agboard CLI + hooks" --> M[("Work model: plain files")]
    U["You: board, phone, chat, CLI"] --> M
```

To see it for yourself, [try the demo](https://fooqoo.github.io/remote-agent-project/demo/) in your browser, with nothing to install. It walks you through the first-run guide on sample data, and reloading the page starts it over.

## How delegation works

1. **Ask AI to plan.** Tell your agent what you want, in plain words.
2. **It plans.** The agent puts an epic and its tasks in Backlog, each task with acceptance conditions, and asks the questions it cannot settle itself.
3. **Start it.** Move the plan from Backlog to Todo, and the agent starts working. Until you do, the agent leaves the plan alone. When you ask for the work itself rather than a plan, the tasks go straight to Todo.
4. **You answer on the way.** The agent works through the tasks in order and stops for you only when your intent is unclear, your preference decides it, an action cannot be undone, or the work grows beyond what you asked.
5. **You receive the result.** When the agent has verified every acceptance condition of a task and nothing is waiting on you, the task moves to Done by itself, and what was done and decided stays in its history and results.

You take part in two ways. When the agent stops to ask, you answer wherever is easiest, and the answer is recorded once (human in the loop). While it works, you can watch, move a card back, check a condition, or rewrite a plan without stopping it, and the agent follows the change (human on the loop). See [The work model](https://fooqoo.github.io/remote-agent-project/guide/work-model) and the [Quickstart](https://fooqoo.github.io/remote-agent-project/guide/quickstart).

## The Kanban board and Messages

Remote Agent Project has two main screens: the Kanban board and Messages. Watch the work on the Kanban board and answer the agent in Messages. With these two, the project moves on.

- **The Kanban board.** The plan and the work sit in the Backlog, Todo, Doing, and Done lanes. You see at a glance how far it has come and which task is stuck, and you can step in on a card without stopping the agent. [Using the Kanban board](https://fooqoo.github.io/remote-agent-project/guide/watch/board)
- **Messages.** The agent's questions and your requests gather in one place. Pick an option to answer, and the agent takes your answer and carries on. [Decisions](https://fooqoo.github.io/remote-agent-project/guide/delegate/decisions)
- **Epics and progress.** An epic holds the plan and the order of its tasks, and the progress table returns the work that can move next to your agent. [Epics and progress](https://fooqoo.github.io/remote-agent-project/guide/watch/epics)
- **Check from anywhere.** Away from your desk, open the Kanban board and Messages on your phone or tablet with remote access, watch the work, and answer the agent. [Remote access](https://fooqoo.github.io/remote-agent-project/guide/watch/remote-access)
- **Project docs.** Open the design notes and specs in your project's `docs/` folder right from the Kanban board. In public preview. [Project docs](https://fooqoo.github.io/remote-agent-project/guide/watch/docs)

You can also answer in the chat with your agent, and the `agboard` command is what the agent and your scripts use. Plans and results are Markdown files on your machine (`EPIC.md` and `TASK.md`), with acceptance conditions and history in the frontmatter.

See the [usage guide](https://fooqoo.github.io/remote-agent-project/guide/) for editing, attachments, archiving, and settings.

<details>
<summary>Epic progress and mobile drawer screenshots</summary>

<img src="docs/images/epic.png" alt="Epic editor with a scrollable task progress panel and a full-height Markdown plan" width="860">

<img src="docs/images/mobile.png" alt="Mobile bottom drawer with Body, Conditions, History, and Epic tabs" width="300">

</details>

## Install

Remote Agent Project runs on macOS 15 or later, on Apple Silicon and Intel. Install it with [Homebrew](https://brew.sh). You do not need Rust or Node.js, and you do not build anything.

```sh
brew install fooqoo/tap/agboard
agboard --version
```

Homebrew has its own requirements, such as the Command Line Tools on some Macs; see its documentation. To build from source, see the [developer guide](https://fooqoo.github.io/remote-agent-project/dev/getting-started/setup).

## Set up

Set up your agents once, then create a project for your working folder:

```sh
agboard setup
cd my-project
agboard project create "My project"
```

`setup` creates the data folder and asks which agents you use (Codex, Claude Code, or both). It shows the plan, and after you answer `y` it installs the Remote Agent Project plugin (the Skill and the Hook) with each agent's own plugin command, lets the agents use the shared folder, and, for Codex, trusts the plugin's hooks. It works in any folder and needs no project. `project create` binds the current folder to a project; for an existing project, run `agboard project bind "My project"`. See [Working with agents](https://fooqoo.github.io/remote-agent-project/guide/delegate/agents#set-up-your-agents).

## Start

```sh
agboard serve
```

Open [http://127.0.0.1:7420/](http://127.0.0.1:7420/), select your project, and choose **Ask AI**. Agents do not need you to keep it running: a command that waits for you, and the agent hook, start the server in the background, and it stops by itself after 30 minutes without use. A server started this way opens the project's board in your browser unless a board tab is already open, and `agboard open` opens it at any time. Most board commands use `--project NAME`; `agboard progress` and hooks resolve the project from the current folder unless explicitly overridden.

To check progress and answer questions from your phone, open **Settings** → **Remote connection** and connect with ngrok (your ngrok authtoken) or Tailscale (a private address on your own Tailscale network). The phone has to enter a 4-digit passcode that the board shows on your computer and that changes each time the connection starts; the full board stays on your computer. You can also start it with `NGROK_AUTHTOKEN` set and `agboard serve --monitor ngrok`, which prints the passcode. A 4-digit passcode is weaker than an account sign-in, so keep the address private; the [remote access guide](https://fooqoo.github.io/remote-agent-project/guide/watch/remote-access) explains the limits.

## Update

Update the command. The Remote Agent Project plugin follows it:

```sh
brew upgrade fooqoo/tap/agboard
```

The plugin updates itself: when a new agent session starts and the plugin differs from the one your `agboard` ships, it is reinstalled in the background and applies from the next session. Run `agboard update` yourself only when the automatic update could not finish, for example when Codex has to trust a changed hook definition, or to repair the plugin. It shows what will change and asks before it runs; `agboard update --yes` answers the question in advance. Restart `agboard serve` after an upgrade.

## Feature stages

Remote Agent Project mixes generally available (GA) features and features in public preview. Docs, and questions and requests are in public preview and may change. GA is not a promise that nothing changes or that nothing is broken. See [Feature stages](https://fooqoo.github.io/remote-agent-project/guide/feature-stages).

## License

Remote Agent Project is licensed under the [MIT License](LICENSE).
Bundled third-party components retain their respective licenses;
see [Third-party notices](THIRD_PARTY_NOTICES.txt).

## Documentation

- [Usage guide](https://fooqoo.github.io/remote-agent-project/guide/) — browser operations, CLI examples, agent workflow, shared files, and backups.
- [Remote access](https://fooqoo.github.io/remote-agent-project/guide/watch/remote-access) — connect a phone with ngrok or Tailscale and a passcode, what the monitor shows, and how to check it.
- [Releases](https://github.com/FooQoo/remote-agent-project/releases) — what each published version changes.
- [The Remote Agent Project plugin](plugins/agboard/README.md) — what `setup` installs for Claude Code and Codex, and how the hooks work.
- [Contributing](CONTRIBUTING.md) — development and verification.
