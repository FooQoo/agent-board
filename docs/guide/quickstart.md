---
title: Quickstart
---

# Quickstart

In about ten minutes you delegate your first piece of work: you ask for what you want with **Ask AI**, the board starts a planning session that puts a plan on the board, you answer its questions, you run the plan, and you watch the agent work until the tasks reach Done.

You need a running installation and an agent. If you have not installed `agboard` and set up your agent, start with [Install and start](./getting-started) and [Working with agents](./delegate/agents#set-up-your-agents). The agent needs a tool (Codex or Claude Code) chosen in **Settings** → **Agents**.

## 1. Open a project and the board

Create a project for the folder you want the agent to work in, and open the board:

```sh
cd path/to/your/project
agboard project create "My project"
agboard serve
```

Open [http://127.0.0.1:7420/](http://127.0.0.1:7420/) and select **My project** in the header. The board is empty for now. The agent writes the plan, so you do not need to add any tasks yourself, and you do not start any session yourself: the board starts the agents.

## 2. Ask for what you want

Choose **Ask AI** in the board's header and ask for a piece of work that is more than one step, in your own words. For example:

> Add a dark mode to the settings page, and update the docs.

Choose **Send request**. The board starts a planning session with the agent that has the planning role, and the request counts under **Your requests** in the **Messages** band. In **Ask AI** you can also choose another agent for this one request, or choose whether to take it only as far as a plan or go on to implementation.

You do not set up tasks or conditions. The planning session reads your project and registers a plan: an epic with its goal and scope, and the tasks in the order they will be done, each with its acceptance conditions and the results it will deliver. If you asked for the plan only, the cards wait in the Backlog, which means "do not start", so none of them starts yet. Open the request in **Messages** to follow its planning: it shows whether the session is planning, waiting for your answer, or finished, and which cards it made.

## 3. Answer the questions

The planning session asks what it cannot settle itself, with choices and a recommendation. Every question is on the board, in the **Messages** band and on the tasks that wait for the answer, which show **Awaiting answer**. A request whose planning session ended with a question shows **Awaiting answer** in its planning log. Answer wherever is easier: choose an option on the board or on your phone, or reply in the chat in your own words. The first answer recorded is the one that counts, and answering resumes the planning. See [Decisions](./delegate/decisions).

The agent changes the plan as your answers say, and may ask a little more. If it has no questions, it skips this step.

## 4. Send the plan to Todo and run it

Once your questions are answered and you are happy with the plan, send its cards from the Backlog to Todo: choose **Send to Todo** in a card's details, or **Send N to Todo** in the epic's details. The cards of one epic move together. If a question is still open, the board asks you to confirm the send. If you want something changed first, send a request with **Ask AI** and name the card in it.

Then start the work. Open a card and choose **Run now**, or choose **Run epic** on a card of an epic to run the whole epic as one session. The board starts the card's agent, connects its session itself, and opens the run. There is nothing to connect by hand. If every session of the agent is in use, the run waits and the run log says so.

## 5. Watch it run

After the start the agent works through the tasks without asking each time. On the board, a task moves to Doing and shows **Running** while the agent works on it. Open the card's run log to follow what the agent says and does as it happens. Select a task and open the **History** tab to read what the agent did and why. Check the **Conditions** tab for how many acceptance conditions are done.

The agent stops for you only when your intent is unclear, your preference decides it, an action cannot be undone, or the work grows bigger than you asked. Each stop is a question on the board, and you answer it the same way as before.

You can step in without being asked. With **Ask AI**, choose the card as its target, and the board delivers what you write in the way that fits: a note to the running session, a note that resumes a stopped session, the answer to the card's open question, or an instruction for a card that has not started (see [Step in](./delegate/agents#step-in)). You can also stop the run, move a card back, check or uncheck a condition, or rewrite a task. See [The board](./watch/board).

## 6. See it reach Done

When the agent has delivered the results it planned for a task, has verified every acceptance condition, and nothing is waiting on you, the task moves to **Done** by itself, as long as the server is running. When the last task is done, the epic's work is complete. Its history keeps the reasons, so you can read back what was decided and how it was checked.

If a run stops on the way, the card shows why, for example that you stopped it, that the agent reached its usage limit, or that the run ended with conditions unmet. The board resumes the run on its own when a second try can undo the stop, and hands it to another agent when the first one ran out of usage or needs to sign in. See [Automatic recovery and hand-over](./delegate/agents#automatic-recovery) and [A run stopped](./operations/troubleshooting#a-run-stopped).

## Try the loop without an agent

If you want to see the whole loop first, without an agent, use the first-run guide. It plays the agent for you in the browser.

### The first-run guide

The first time you open a board in this data area, Agent Board offers a short guide. Choose **Start guide** to see the whole loop: you send a request with **Ask AI**, the agent turns it into a plan on the board, asks you a question, and then does the work. The guide runs in your browser: it simulates the agent and draws the plan over the board. Your board and your data are never changed. No AI agent or API key is needed. You send a prepared sample request from the real **Ask AI** window (you can pick a sample card for it with **Card**) and answer the agent's question in the same answer form you use for real questions, and nothing you send or choose there goes anywhere.

- **Skip** closes the guide. The guide is not shown again in this data area.
- **End guide** ends the guide early, and so does Escape, unless you are typing in an answer field. Like **Skip**, it closes the guide for good. **Finish and get started** at the last step also closes it for good.

You can open the guide again at any time, on the screen you are using, whatever it did before. Open Settings and choose **Try it** in the **Tutorial** row. A guide you start this way never changes whether the data area offers it by itself.

## What you learned

- You ask with **Ask AI**, and the board starts a planning session that proposes a plan; you do not write it.
- You answer the questions, send the plan to Todo, and run it; the board starts the agent and connects its session itself.
- Tasks move through **Todo → Doing → Done**, and agents in Doing report **Idle**, **Running**, or **Paused**, and a task that waits for you shows **Awaiting answer**.
- Every change is recorded in the task's history with a reason, and the run log keeps what the agent said and did.
- An agent asks you a question with **Awaiting answer**, and you answer on the task.
- You can step in at any time with **Ask AI**, and stop a run.
- When the planned results have arrived and all acceptance conditions are done, an AI-owned task finishes by itself.

## Next

- [The work model](./work-model): the ideas behind what you just did.
- [Working with agents](./delegate/agents): the full planning and question flow.
- [The board](./watch/board): everything you can do in the browser.
