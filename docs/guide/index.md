---
title: Introduction
---

<script setup>
import { withBase } from 'vitepress'
</script>

# Introduction

<video class="demo-video" :src="withBase('/videos/demo.mp4')" :poster="withBase('/videos/demo.jpg')" autoplay muted loop playsinline></video>

Agent Board is a local task board that you share with your coding agents, Claude Code and Codex. You ask an agent for work in its chat, as you always do. The agent plans the work as tasks on the board, reports on each one as it goes, and records what it delivered. You follow it all on the board, from your computer or your phone, and the [Lamp](./watch/lamp) shows which of your chats are waiting for you.

Want to see it for yourself? [Try the demo](https://fooqoo.github.io/agent-board/demo/) in your browser, on sample data, with nothing to install.

## The problem: a long job is hard to follow

You can hand a big piece of work to an AI agent, but the plan, the progress, and what was decided live only in the chat. The agent may stop, wander, or call the work done too early, a new session starts without the context, and with several chats open you lose track of which one is waiting for you.

Agent Board keeps all of that outside the chat. It is made for people building a product alone with Codex or Claude Code.

## What the board keeps

The board never starts, stops, or supervises an agent. The agent reads the board with the `agboard` command and reports on it, and the board keeps four things in one place:

- **A plan in order.** The goal is broken into epics and tasks. Epics group the work and set its order, and the agent reads the order to know what to do next.
- **A definition of done.** Each task says up front what has to be true for it to be finished (its acceptance conditions) and what it will deliver (its planned results). The task moves to Done by itself once the results have arrived and every condition is checked.
- **What is going on now.** Each task sits in a lane (Backlog, Todo, Doing, or Done), and a task in Doing is being worked on. The [Lamp](./watch/lamp) shows which chats are working or waiting for you.
- **A record of what was done and decided.** Moves, decisions, and checks are kept as history with their reasons, and results record the outcome, so a new session can continue where the last one stopped.

Everything stays in a data folder on your machine, and plans are Markdown files (`TASK.md` and `EPIC.md`) that you and the agent both read. See [The work model](./work-model) for the elements, the states, and what Agent Board guarantees.

## How it goes

1. **Ask in the chat.** Open Claude Code or Codex in your project folder and ask for what you want, in your own words.
2. **The agent plans.** It puts an epic and its tasks on the board, each with acceptance conditions. A request for the plan only waits in the Backlog until you send it to Todo.
3. **The agent works and reports.** It moves a task to Doing, writes down its decisions, and records results. When it needs you, it asks in its chat.
4. **You receive the result.** When the planned results of a task have arrived and every condition is checked, the task moves to Done by itself, and its history and results stay.

```mermaid
flowchart LR
    R["You: ask in the chat"] --> P["Agent: plans tasks on the board"]
    P --> W["Agent: works and reports"]
    W -- "asks in the chat" --> R
    W --> D["Done: results delivered, conditions checked"]
```

[Quickstart](./quickstart) takes you through this once, and [Working with agents](./delegate/agents) describes it in full.

## Watching the work

![Desktop board with tasks in the lanes, acceptance counts, and the detail panel](../images/board.png){.screenshot}

The board shows the lanes, and every task shows how many of its acceptance conditions are done. You can move a card, check a condition, or rewrite a plan, and the agent follows the change the next time it reads the board. On the go, [remote access](./watch/remote-access) shows the same board on your phone. Work you did in an ordinary chat goes onto its card with one sentence, such as "return this to #42" (see [Return work from an ordinary chat](./delegate/agents#return-from-chat)).

## Where to start

New here? Read the first four pages in order.

1. [Install and start](./getting-started): install `agboard`, set up your agent, and open the board.
2. [Quickstart](./quickstart): ask for your first piece of work and watch it reach Done.
3. [The work model](./work-model): the few ideas that explain everything else.
4. [Working with agents](./delegate/agents): how the agent plans, reports, and finishes.

## Find what you need

| I want to… | Read |
| --- | --- |
| Hand a piece of work to an agent | [Quickstart](./quickstart) and [Working with agents](./delegate/agents) |
| Register a settled plan, or take stock of the work in progress | [Planned tasks and inventory](./delegate/inventory) |
| See which chats are waiting for me | [Lamp](./watch/lamp) |
| Move and review tasks | [The board](./watch/board) |
| Group tasks and see what to do next | [Epics and progress](./watch/epics) |
| Write a task and attach images | [Editing and image attachments](./watch/editing) |
| Read and edit the project's Markdown documents | [Project docs](./watch/docs) |
| Check on the board from my phone | [Remote access](./watch/remote-access) |
| Look up a command | [CLI reference](./reference/cli) |
| Edit `TASK.md` or `EPIC.md` by hand | [Markdown file format](./reference/file-format) |
| Know where files live, back them up | [Data and backups](./operations/data) |
| Fix something that does not work | [Troubleshooting](./operations/troubleshooting) |

For what the Agent Board plugin installs in Claude Code and Codex, see the [plugin guide](https://github.com/FooQoo/agent-board/blob/main/plugins/agboard/README.md). If you want to change Agent Board itself, read the [developer guide](../dev/).
