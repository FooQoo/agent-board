---
title: Quickstart
---

# Quickstart

In about ten minutes you hand your first piece of work to an agent: you ask for it in the chat, the agent puts a plan on the board, and you watch the tasks move until they reach Done.

You need the Agent Board plugin installed in Claude Code or Codex. If you have not done that yet, start with [Install and start](./getting-started).

## 1. Open a project and the board

Create a project for the folder you want the agent to work in, if it has none yet (the agent shows you the full command; see [Run `agboard` commands](./getting-started#run-agboard-commands)):

```sh
cd path/to/your/project
agboard project create "My project"
```

Then open Claude Code or Codex in that folder and run `/agboard:board` (`$board` in Codex). The board opens in your browser, at an address such as [http://127.0.0.1:7420/](http://127.0.0.1:7420/), with **My project** in the header. The board is empty for now: the agent writes the plan, so you do not add tasks yourself.

## 2. Ask in the chat

In the same chat, or a new session in the same folder, ask for a piece of work that is more than one step, in your own words. For example:

> Plan this on the board and do it: add a dark mode to the settings page, and update the docs.

The agent reads the board, then registers a plan: an epic with its goal and scope, and the tasks in the order they will be done, each with its acceptance conditions. The tasks appear on the board as it writes them.

If you ask for the plan only ("plan it on the board, but do not start"), the tasks wait in the **Backlog**, which means "do not start yet". When you are happy with the plan, send them to Todo: drag a card onto Todo, or choose **Send to Todo** in its details; the epic's details send all its Backlog cards at once (see [The board](./watch/board)). You can also tell the agent "start it" in the chat.

## 3. Watch it work

The agent works through the tasks in order. A task moves to **Doing** while the agent works on it. Select a task and open the **History** tab to read what the agent decided and why, and the **Conditions** tab for how many acceptance conditions are done.

When the agent needs you, it asks in the chat: when your intent is unclear, your preference decides it, an action cannot be undone, or the work grows bigger than you asked. Answer it there. With several chats open, the [Lamp](./watch/lamp) shows which one is waiting for you.

You can change things on the board while it works: move a card, check or uncheck a condition, or rewrite a task. The agent follows the change the next time it reads the board. See [The board](./watch/board).

## 4. See it reach Done

When the agent has delivered the results it planned for a task and every acceptance condition is checked, the task moves to **Done** by itself, as long as the server is running. When the last task is done, the epic's work is complete. Its history keeps the reasons, so you can read back what was decided and how it was checked.

## What you learned

- You ask in the chat, and the agent puts the plan on the board; you do not write it.
- A plan in the Backlog waits until you send it to Todo.
- Tasks move through **Todo → Doing → Done**; the lane is the task's whole status.
- Every change is recorded in the task's history with a reason.
- The agent asks you in its chat, and the Lamp shows which chat is waiting.
- When the planned results have arrived and all acceptance conditions are checked, an AI-owned task finishes by itself.

## Next

- [The work model](./work-model): the ideas behind what you just did.
- [Working with agents](./delegate/agents): the Skills, the hooks, and the commands the agent uses.
- [The board](./watch/board): everything you can do in the browser.
