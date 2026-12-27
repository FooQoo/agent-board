---
title: The work model
---

# The work model

Agent Board is built around a model of the work, not around a screen. The model lets an agent know what to do next, when it is finished, and what to leave behind. The board, the `agboard` command, and the files are all ways into the same model. The board keeps what the agent reports; it never starts, stops, or supervises the agent. Read this page once you have tried the loop; the other pages build on it.

## The elements

| Element | What it is | What it does for the agent |
| --- | --- | --- |
| **Project** | One board, bound to the folder you work in. It has its own epics, tasks, and history. | Fixes the scope of the work. If no project is found, the agent stops and tells you rather than guessing. |
| **Epic** | A goal, with an order for its tasks. | Gives the order in which to take the tasks. |
| **Task** | One piece of work that can be reviewed on its own, owned by **AI** or **User**. The owner is fixed when the task is created. | Sets the unit of work and who does it. |
| **Acceptance conditions** | A checklist on each task that says what the finished behavior is. | Is the test for being finished. |
| **Planned results** | What the task will deliver, decided at planning time. One of them is the final result, a report of what was made. | Says what to hand back. The task is complete when they have arrived. |
| **Run state** | What the agent last reported about a task in Doing: Idle, Running, or Paused. | Tells you, and the next session, whether someone is on it. |
| **History** | A time-ordered list of what happened, each entry with a time and a reason. | Lets a new session continue from where the last one stopped. |
| **Draft** | A task or epic you are still writing in the browser. | Keeps agents from working on it. |
| **Backlog** | A lane for settled plans that must not be started yet. | Means "do not start": it reaches Todo only when you send it, or tell the agent to. |
| **Archive** | Tasks you have put away. | Stops all writes to them. |

A task also has a **title** and a **body** in free Markdown for the plan, the verification results, and links. A task belongs to at most one epic, and the epic's order and the task's place in a lane are separate things.

The board keeps its data in a folder on your machine (by default `~/.agent-board/`): task metadata in a database, and the plans as Markdown files, `TASK.md` and `EPIC.md`, in the project's shared folder. The browser, the `agboard` command, and the agents all work on the same data. See [Data and backups](./operations/data).

## States

A task is in one of four **lanes**: **Backlog** for plans that must not start yet, **Todo** for work that has not started, **Doing** for work in progress, and **Done** for finished work. An AI-owned task in Doing also shows its **run state**.

| Owner | Backlog | Todo | Doing | Done |
| --- | --- | --- | --- | --- |
| **AI** | Idle | Idle | Idle, Running, Paused | Idle |
| **User** | Idle | Idle | Idle | Idle |

- The run state is what the agent reported with `agboard state`. The board stores it as it is and never works it out from anything else, so Running means "the agent said so last", not a live check.
- **Idle** means nobody is working on the task.
- **Running** means the agent is working on it.
- **Paused** means the agent stopped working on it before it was finished. An agent sets it only when the stalled-task reminder flags a Running task with no history for 30 minutes and the agent is not working on it.
- In Doing, the state changes only from Idle to Running, from Running to Paused, and from Paused to Running; anything else is refused.
- Moving a task into or out of Doing resets it to Idle. Reordering a task inside Doing keeps its state.
- Tasks you own are always Idle.

## Completion: planned results and automatic Done {#completion}

A task is complete when the results it planned have been delivered. At planning time, an AI-owned task gets acceptance conditions, which say what the finished behavior is, and planned results, which say what it will deliver. An AI task needs at least one condition: without it, the task cannot be sent to Todo or moved to Doing, though a Backlog plan can be saved without one. If no results are planned, the board adds the final one, "A report of what was made (1 to 3 lines)". A task you own needs neither.

An agent checks a condition only after it has verified it. When the agent records the final result of an AI-owned task, every result planned for it has arrived, and every condition is checked, the task moves to **Done** by itself while the server is running, and the history records why. Checking the last condition is not enough on its own. A final result is refused while a condition is unmet. A result counts when it is recorded; you read it afterwards, and tell the agent if you disagree. Tasks you own and drafts do not finish automatically. See [When a card is done](./delegate/agents#when-a-card-is-done).

## Epics and the order of work

An epic is a management unit that groups tasks. It has a name, a color, details written in Markdown, and an order for its tasks. Agents read the order to choose what to do next. An epic has no planned results; it is complete when every card of it is Done or archived. See [Epics and progress](./watch/epics).

## History

Every change adds an entry to the task's history: moves, state changes, checked conditions, results, and the decisions agents write down. Each entry has only a time and a reason. An agent records a decision in the reason of the move or state change it leads to, and writes a separate note only for a decision that changes nothing but matters later. The History tab shows it, newest first.

## What Agent Board guarantees

These rules are kept by Agent Board itself, not left to the agent's good manners:

- **Who owns a task never changes.** The owner is fixed when the task is created.
- **Only valid states exist.** A lane and a run state that do not go together are refused. In Doing, only Idle to Running, Running to Paused, and Paused to Running are allowed. An agent cannot move a task from Doing back to Todo; you can.
- **Done means the planned results arrived.** An AI-owned task needs its final result recorded, every planned result delivered, and every condition checked. The check is made again on the latest data at the moment it moves, and the reason goes into the history.
- **Finished work stays finished.** An agent cannot change a Done task, except to add a missing final result or set its planned version. If you move it back, it can be worked on again. A Done task does not go back by itself when you uncheck a condition.
- **Drafts, the Backlog, and archives are fenced off.** An agent cannot touch your drafts, cannot start a Backlog task, and nobody can write to an archived task.
- **Everything leaves a reason.** Changes to lanes, states, conditions, and results are recorded in the history with their reasons. Task numbers are never reused.
- **A broken record is not guessed at.** A malformed history is reported as an error rather than read loosely.
- **Rewriting a plan keeps the record.** Replacing a task's body and conditions keeps its history.

## Where you step in

You talk to the agent in its chat. The agent asks you there only when your intent is unclear, your preference decides it, an action cannot be undone, or the work grows bigger than you asked; this line is part of the agent's Skill. With several chats open, the [Lamp](./watch/lamp) shows which ones are waiting for you.

On the board you can move a card back or to Done, check a condition, rewrite a body or conditions, archive, or delete. The agent follows the change the next time it reads the board. See [The board](./watch/board).

## What still relies on the agent {#relies-on-agent}

Some things are not enforced by Agent Board. They depend on the agent following its Skill, so know where they are:

- **Reporting at all.** The board shows only what the agent reports. A Running task can look active when its agent has stopped; the stalled-task reminder and the [inventory reminder](./delegate/agents#inventory-reminder) ask the agent to catch up.
- **Pull requests.** The board does not check whether a pull request was merged. When a planned result says merged, the agent checks before it records the result.
- **Editing the files directly.** OS write access can still change `TASK.md` without these checks or automatic history. For Doing and later tasks, the agent uses `agboard edit` for the body and `agboard acceptance check <id> <AC-n>` for verified conditions.
- **Automatic Done needs the server.** It happens only while `agboard serve` is running, so a finished task can wait in Doing until it is.
- **Your own tasks.** Tasks you own are recorded, not verified.
- **Epic details.** An epic completes when its cards are Done or archived. Any completion conditions you write in its body are for people and are not checked.

## Other approaches and where Agent Board fits {#compare}

Agent Board is a board where agent work is planned and tracked, so it sits next to methods and tools like these:

- [AI-DLC](https://aws.amazon.com/blogs/devops/ai-driven-development-life-cycle/): a method from AWS in which the AI drafts plans, code, and tests and people validate each step.
- Spec-driven development with [GitHub Spec Kit](https://github.com/github/spec-kit) and [Kiro](https://kiro.dev/docs/specs/): writing a spec before the code and treating it as the source of truth.
- [Vercel Board](https://vercel.com/blog/introducing-vercel-board): an experimental message board where a team's people and coding agents share work.
- [Backlog.md](https://github.com/MrLesk/Backlog.md): a Markdown-native task manager and kanban board for a Git repository.

Methods like these combine well with Agent Board: a spec or a phase plan can live in an epic, with each step as a task.

### Agent Board's strengths

- **Done is decided by conditions and results you set first.** A task finishes only when its planned results have arrived and all its acceptance conditions are checked.
- **It stays out of the agent's way.** You keep using Claude Code or Codex in your own chat; the board never starts, stops, or interrupts it.
- **You can see where everything stands.** The board shows the plan and its progress, and the Lamp shows which chats wait for you, on your computer or your phone.
- **Another session can pick up the work.** Every task keeps a history of what was done and why.
- **Local data, any agent.** Data stays on your machine, and any agent that can run `agboard` can use it; the plugin covers Claude Code and Codex.

## Next

- [Quickstart](./quickstart): hand over a piece of work and see these rules at work.
- [Working with agents](./delegate/agents): how an agent plans, reports, and finishes.
- [The board](./watch/board): watch and change the work from the browser.
