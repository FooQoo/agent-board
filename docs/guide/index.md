---
title: Introduction
---

<script setup>
import { withBase } from 'vitepress'
</script>

# Introduction

<video class="demo-video" :src="withBase('/videos/demo.mp4')" :poster="withBase('/videos/demo.jpg')" autoplay muted loop playsinline></video>

Agent Board lets big work move on without you driving it. You ask AI to plan the work with **Ask AI**, move the plan to Todo and run it so that the board starts the agent, and answer the decisions it raises along the way. You then receive results that were checked against the acceptance conditions: when the planned results of a task have arrived and every condition is verified, the task moves to Done on its own.

Want to see it for yourself? [Try the demo](https://fooqoo.github.io/agent-board/demo/) in your browser, with nothing to install. It opens the first-run guide on sample data, in Japanese when your browser prefers Japanese and in English otherwise. Reloading the page starts it over.

## The problem: a long job needs someone to drive it

You can hand a big piece of work to an AI agent, but it rarely runs to the end on its own. It wanders, stops, or calls the work done too early, so someone has to turn the request into a plan, notice when the agent is stuck or off course, catch the question that scrolled past in the chat, explain the work again after a new session starts, and check at the end whether it is really done. The agent works, and you keep driving.

Agent Board is built to cut that driving down. It starts the agent for you, supervises each session, and gives the agent the project management it lacks, so that you can ask for the work, answer when you are asked, and spend the rest of your time on something else, such as thinking about your product's features and strategy. It is made for people building a product alone with Codex or Claude Code.

## Agent Board: project management for agents

An agent such as Claude Code or Codex already has what it needs to act: tools, context, and a loop. What it lacks is a model of the project around the work. Agent Board is that layer, shared between your agent and you: the board starts the agent, the agent plans and reports, and you answer. It keeps four things in one place:

- **A plan in order.** The goal is broken into epics and tasks. Epics group the work and set its order, and tasks are the pieces that can be reviewed on their own. The agent reads the order to know what to do next.
- **A definition of done.** Each task says up front what has to be true for it to be finished, in its acceptance conditions, and what it will deliver, in its planned results. The agent checks the conditions before it calls the task done, and the task is complete when the planned results have arrived.
- **Questions the agent must stop for.** When a decision is yours, the agent asks with choices and waits, instead of deciding alone. The question and your answer are recorded once, whichever monitor you answer in.
- **A record of what was done and decided.** Every move, question, answer, and check is kept as history with its reason, results record the outcome, and the run log keeps what the agent said and did, so a new session or a different agent can continue from where the last one stopped, and you can read back what happened.

Everything is stored as plain files on your machine, and you and the agent read and write the same files. See [The work model](./work-model) for the elements, the states, and what Agent Board guarantees.

## How delegation works

You do not write the plan. You ask, and the agent does the planning on the board.

1. **Ask AI to plan.** Ask for what you want in your own words, with **Ask AI** on the board. The board starts a planning session for the request.
2. **It plans.** The agent puts a plan on the board: an epic, and tasks in work order, each with acceptance conditions and the results it will deliver. It also asks the questions it cannot settle itself.
3. **Start it.** Move the plan from Backlog to Todo, then run it with **Run now** on a card or **Run epic** on an epic. The board starts the agent and connects its session itself. Until you move the plan, the agent leaves it alone. When you ask for the work itself rather than a plan, the tasks go straight to Todo.
4. **You answer on the way.** The agent works through the tasks, records what it does, and decides everything else itself. It calls you in four cases: your intent is unclear, your preference decides it, an action cannot be undone, or the work grows beyond what you asked.
5. **You receive the result.** When the agent has delivered the results it planned for a task, has verified every acceptance condition, and nothing is waiting on you, the task moves to Done by itself, and what was done and decided stays in its history and results. If a run stops on the way, the board shows why, and resumes it or hands it to another agent when it can.

```mermaid
flowchart LR
    R["You: ask AI to plan"] --> P["Agent: plan and questions"]
    P --> A["You: answer and run it"]
    A --> W["Board starts the agent: works in order"]
    W -- "unclear, preference, irreversible, bigger" --> Q["You: answer"]
    Q --> W
    W --> D["Done: results delivered, conditions verified"]
```

[Quickstart](./quickstart) takes you through this once, and [Working with agents](./delegate/agents) describes it in full.

### Trying an idea before you commit to it

Suppose you're considering combining two signup screens. After talking it through with Claude, ask your agent to make a clickable mockup with the existing fields and attach screenshots of both layouts at phone width. Those are the acceptance conditions for this task.

Open the mockup. If the longer form pushes the submit button out of sight, you might keep the two screens and try removing an optional field next. The comparison gives you enough to make that call before spending time on a full implementation.

## Watching and answering

The board is one monitor for the work. A monitor is not watch-only: your phone, the chat, and the CLI show the same work, take the same answers, and let you step in. Wherever you look from, there are two ways to take part.

- **Answer when asked (human in the loop).** When the agent stops for a decision, you answer on the board, on your phone, in the chat, or with the CLI. The answer is recorded once, and the agent resumes. See [Decisions](./delegate/decisions).
- **Watch and step in (human on the loop).** The agent keeps working while you look. You follow it in the run log, send it a note with **Ask AI**, stop the run, move a card back, check an acceptance condition, or rewrite a plan, and the agent follows the change. See [The board](./watch/board).

![Desktop board with a question on its task, acceptance counts, and four detail tabs](../images/board.png){.screenshot}

The board shows Todo, Doing, and Done. Here a task in Doing is waiting for your answer, and every task shows how many of its acceptance conditions are done. On the go, the [remote access](./watch/remote-access) shows the same work on your phone. You can also manage the board from a chat you opened yourself, once you approve that chat as an orchestrator (the `/orchestrate` skill). Work you did in an ordinary chat goes onto its card with one sentence, such as "return this to #42" (see [Return work from an ordinary chat](./delegate/agents#return-from-chat)). The `agboard` command is the one the agent and your scripts use.

## Where to start

New here? Read the first four pages in order.

1. [Install and start](./getting-started): install `agboard`, set up your agent, and open the board.
2. [Quickstart](./quickstart): delegate your first piece of work and watch it reach Done.
3. [The work model](./work-model): the few ideas that explain everything else.
4. [Working with agents](./delegate/agents): how the agent plans, asks, and finishes.

## Find what you need

| I want to… | Read |
| --- | --- |
| Hand a piece of work to an agent | [Quickstart](./quickstart) and [Working with agents](./delegate/agents) |
| Answer a question from an agent | [Decisions](./delegate/decisions) |
| Add, move, and review tasks | [The board](./watch/board) |
| Follow a running agent, send it a note, or stop it | [The board](./watch/board) and [Working with agents](./delegate/agents) |
| Group tasks and see what to do next | [Epics and progress](./watch/epics) |
| Write a task and attach images | [Editing and image attachments](./watch/editing) |
| Read and edit the project's Markdown documents | [Project docs](./watch/docs) |
| Check on the board from my phone | [Remote access](./watch/remote-access) |
| Look up a command | [CLI reference](./reference/cli) |
| Edit `TASK.md` or `EPIC.md` by hand | [Markdown file format](./reference/file-format) |
| Know where files live, back them up | [Data and backups](./operations/data) |
| Fix something that does not work | [Troubleshooting](./operations/troubleshooting) |

For what the Agent Board plugin installs in Claude Code and Codex, see the [plugin guide](https://github.com/FooQoo/agent-board/blob/main/plugins/agboard/README.md). If you want to change Agent Board itself, read the [developer guide](../dev/).
