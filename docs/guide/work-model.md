---
title: The work model
---

# The work model

Agent Board is built around a model of the work, not around a screen. The model lets an agent know what to do next, when it is finished, when to ask you, and what to leave behind. The board, the `agboard` command, and the files are all ways into the same model, and the board is also what starts and supervises the agent. Read this page once you have tried the loop; the other pages build on it.

## The elements

| Element | What it is | What it does for the agent |
| --- | --- | --- |
| **Project** | One board, bound to the folder you work in. It has its own epics, tasks, questions, and history. | Fixes the scope of the work. If no project is found, the agent stops and tells you rather than guessing. |
| **Epic** | A goal, with an order for its tasks. | Gives the order in which to take the tasks. |
| **Task** | One piece of work that can be reviewed on its own, owned by **AI** or **User**. The owner is fixed when the task is created. | Sets the unit of work and who does it. |
| **Acceptance conditions** | A checklist on each task that says what the finished behavior is. | Is the test for being finished. |
| **Planned results** | What the task will deliver, and when, decided at planning time. One of them is the final result, a report of what was made. | Says what to hand back. The task is complete when they have arrived. |
| **Agent** | A registered worker with a tool (Codex or Claude Code), a role (planning, execution, both, or none), and a limit on how many sessions it runs at once. | The board starts a session for it to plan a request or to run a card. |
| **Run** | A session the board started for a card or an epic, with its run log. | Gives the session its connection to the board and a place to be watched, stopped, and resumed. |
| **Question** | A decision the agent asks you for, usually with choices and a recommendation. | Makes the agent stop and wait. |
| **Request** | A message you write with **Ask AI**: a new piece of work, or a note to a card. | Starts a planning session, or reaches the card's session, depending on the target. |
| **History** | A time-ordered list of what happened, each entry with a time and a reason. | Lets a new session, or another agent, continue from where the last one stopped. |
| **Draft** | A task or epic you are still writing in the browser. | Keeps agents from working on it. |
| **Backlog** | A lane for settled plans that must not be started yet. | Means "do not start": agents never start it, and it reaches Todo only by a send: you send it, or an agent does when you tell it to. |
| **Archive** | Tasks you have put away. | Stops all writes to them. |

A task also has a **title** and a **body** in free Markdown for the plan, the results, and links. A task belongs to at most one epic, and the epic's order and the task's place in a column are separate things.

Everything is stored as plain files in a folder on your machine (by default `~/.agent-board/`). The browser, the `agboard` command, and the agents read and write the same files. See [Data and backups](./operations/data).

## States

A task is in one of three **columns**: **Todo** for work that has not started, **Doing** for work in progress, and **Done** for finished work. An AI-owned task in Doing also shows what its agent is doing: **Idle**, **Running**, or **Paused**. For a card the board runs, this is read from the run itself, together with the reason (see [Working with agents](./delegate/agents#why-a-run-stopped)).

| Owner | Todo | Doing | Done |
| --- | --- | --- | --- |
| **AI** | Idle | Idle, Running, Paused | Idle |
| **User** | Idle | Idle | Idle |

- **Idle** means the agent is not working on the task.
- **Running** applies to AI tasks in Doing only. For a card the board runs, it follows the run, so a session that was killed or stalled stops showing Running. For a task the board does not run, it is what the agent last reported, and it is not a live check.
- **Paused** means the task is in Doing and its run has stopped. A task becomes Paused when an agent asks a question while running (see below), when you stop the run, when the run fails, reaches a usage limit, or ends with conditions unmet, or when it records nothing for a long time. The card says which.
- In Doing, the state changes only from Idle to Running, from Running to Paused, and from Paused to Running; anything else is refused.
- **Awaiting answer** is not a state and is not set by anyone. It is worked out from the questions: any task, in any column and of any owner, shows Awaiting answer while it refers to an open question. The label replaces the state label, and a task that is not in Doing shows no state label otherwise.
- Moving a task into Doing or out of Doing (to any column) resets its state to Idle, so a task moved into Doing starts Idle. Reordering a task inside Doing keeps its state. Moving a task keeps its open questions.
- Tasks you own are always Idle.

## Questions {#decisions}

When an agent cannot continue without you, it asks you a **question**, usually with a few options and a recommendation. Questions belong to the project, and the task that refers to one shows **Awaiting answer** and shows the question. You choose an option, write a note, or both; the answer goes into the history and the agent reads it before continuing. A question stays open until it is answered.

You can answer on the board, on your phone, in the chat, or with the CLI. The first answer recorded is the one that counts. [Decisions](./delegate/decisions) explains how to answer.

## Completion: planned results and automatic Done {#completion}

A task is complete when the results it planned have been delivered. At planning time, an AI-owned task gets acceptance conditions, which say what the finished behavior is, and planned results, which say what it will deliver and under which condition. An AI task needs at least one condition: without it, the task cannot be sent to Todo or moved to Doing, though a Backlog plan can be saved without one. If the planned results are left out, the board adds the final one, "A report of what was made (1 to 3 lines)". A task you own needs neither.

An agent marks a condition done only after it has verified it. When the agent records the final result of an AI-owned task, every result planned for it has arrived, every condition is done, and nothing is waiting on you, the task moves to **Done** by itself, while the server is running, and the history records why. Checking the last condition is not enough on its own. If the agent tries to record the final result while a condition is still unmet, the board holds the result and asks you what to do. A result counts when it is recorded; you read it afterwards, and send a note back if you disagree. Tasks you own, drafts, and Awaiting answer tasks do not finish automatically. When a task finishes, its state is Idle. See [When a card is done](./delegate/agents#when-a-card-is-done) for the planning rules, and [Markdown file format](./reference/file-format) for the file format.

## Epics and the order of work

An epic is a management unit that groups tasks. It has a name, a color, details written in Markdown, and an order for its tasks. Agents read the order to choose what to do next. An epic has no agent of its own and no planned results; it is complete when every card of it is Done or archived. When you run an epic, the board runs it as one session, one epic and one run. See [Epics and progress](./watch/epics).

## History

Every change adds an entry to the task's history: moves, state changes, questions and answers, checked conditions, and the progress notes that agents add. Each entry has only a time and a reason, so the history reads like a log. The agent also writes down what it did and what it verified. The History tab shows it, newest first.

## What Agent Board guarantees

These rules are kept by Agent Board itself, not left to the agent's good manners:

- **Who owns a task never changes.** The owner is fixed when the task is created.
- **Only the session the board started can change work in progress.** The board starts every run and gives the session its connection itself; there is no connection code to type. Todo plans remain co-editable. Changing an AI task from Doing onward requires the connection of its assigned agent, and a session you opened yourself in a terminal has none. A session cannot bypass the check with `--actor human`. A chat you approve as an orchestrator is the one other way in (see [Manage the board from a chat](./delegate/agents#orchestrator)).
- **Only valid states exist.** A column and a run state that do not go together are refused, and nobody can set a state that does not fit. In Doing, only Idle to Running, Running to Paused, and Paused to Running are allowed.
- **The agent waits when you have not answered.** A task that refers to an open question shows Awaiting answer, and the agent cannot mark it Running. Asking a question about a Running task in Doing, or linking one, pauses it at the same moment and records "Waiting for the answers to Q-1." in its history. After you answer, the agent takes in the answer before the task resumes; until then it stays waiting. An agent also cannot move a task from Doing back to Todo; you can.
- **An answer is recorded once.** The first answer stands and is not overwritten. A question, its answer, and the history of the tasks that refer to it are saved together.
- **Done means the planned results arrived.** An AI-owned task needs its final result recorded, every planned result delivered, every condition done, and no open question. The check is made again on the latest files at the moment it moves, and the reason goes into the history. This is what automatic Done checks. The board holds a final result while a condition is unmet and asks you instead.
- **Finished work stays finished.** An agent cannot change a Done task. If you move it back, it can be worked on again. A Done task does not go back by itself when you uncheck a condition.
- **Drafts and archives are fenced off.** An agent cannot touch your drafts, and nobody can write to an archived task.
- **Everything leaves a reason.** Changes to columns, states, questions, answers, and checked conditions are recorded in the history with their reasons. Task and question numbers are never reused.
- **A broken record is not guessed at.** A malformed history is reported as an error rather than read loosely.
- **Rewriting a plan keeps the record.** Replacing a task's body and conditions keeps its history and its links to questions.

## Where you step in

There are two ways to take part, and both go through the same work model.

| Way | What happens | What you do |
| --- | --- | --- |
| **Answer when asked** (human in the loop) | The agent stops and waits for a decision it cannot make. | Answer a question the agent asks during the work. |
| **Watch and step in** (human on the loop) | The agent keeps working while you look. It follows your change. | Follow the run log, send a note to the running session with **Ask AI**, stop the run, move a card back or to Done, check a condition, rewrite a body or conditions, archive, or delete. |

The agent calls you only in four cases: your intent is unclear, your preference decides it, an action cannot be undone, or the work grows bigger than you asked. This line is part of the agent's Skill. Agent Board refuses to mark a task Running while its questions are open, but it does not block the agent's other actions; the agent stops because its Skill tells it to. Questions come in two kinds: a decision the work waits for, and a notice that tells you what the agent decided and keeps going. In sleep mode, questions are held until sleep ends unless the agent marks one urgent. See [Working with agents](./delegate/agents).

## What still relies on the agent {#relies-on-agent}

Some things are not enforced by Agent Board yet. They depend on the agent following its Skill, so know where they are:

- **Pull requests.** The board does not check whether a pull request was merged. When a planned result says merged, the agent checks before it records the result.
- **Who answered.** Agent Board does not check who actually typed an answer. When you reply in the chat, the agent records your words on the board.
- **Editing the files directly.** OS write access can still change `TASK.md` without these checks or automatic history. For Doing and later tasks, use `agboard edit` for the body and `agboard acceptance check <id> <AC-n>` for verified conditions.
- **Running for tasks the board does not run.** For a card the board runs, Running follows the run. For other tasks it is self-reported, so a task can look active when its agent has stopped.
- **Automatic Done needs the server.** It happens only while `agboard serve` is running, so a finished task can wait in Doing until it is.
- **Your own tasks.** Tasks you own are recorded, not verified.
- **Epic details.** An epic completes when its cards are Done or archived. Any completion conditions you write in its body are for people and are not checked.

## Other approaches and where Agent Board fits {#compare}

Agent Board is a harness where agent work runs and is tracked, so it sits next to methods and tools like these:

- [AI-DLC](https://aws.amazon.com/blogs/devops/ai-driven-development-life-cycle/): a method from AWS in which the AI drafts plans, code, and tests and people validate each step.
- Spec-driven development with [GitHub Spec Kit](https://github.com/github/spec-kit) and [Kiro](https://kiro.dev/docs/specs/): writing a spec before the code and treating it as the source of truth.
- [Vercel Board](https://vercel.com/blog/introducing-vercel-board): an experimental message board where a team's people and coding agents share work.
- [Backlog.md](https://github.com/MrLesk/Backlog.md): a Markdown-native task manager and kanban board for a Git repository.

Methods like these combine well with Agent Board: a spec or a phase plan can live in an epic, with each step as a task.

### Agent Board's strengths

- **Done is decided by conditions and results you set first.** A task finishes only when its planned results have arrived, all its acceptance conditions are done, and no question is open.
- **The board starts the agent for you.** You send a request or run a card, and the board starts, connects, supervises, and resumes the session, and hands it to another agent when a usage limit stops it.
- **The agent asks you and waits.** It asks on the board and stops until you answer, and the agent takes in the answer before the task resumes. You can answer from your phone too.
- **You can watch and step in without stopping the agent.** You see the state as it changes, read the run log, send notes, and move cards, check conditions, or rewrite plans while it works.
- **Another session or agent can pick up the work.** Every task keeps a history of what was done and why.
- **Plain local files, any agent.** Data stays in files on your machine, and any agent that can run `agboard` can use it; the plugin covers Claude Code and Codex.

## Next

- [Quickstart](./quickstart): delegate a piece of work and see these rules at work.
- [Working with agents](./delegate/agents): how an agent plans, asks, and finishes.
- [The board](./watch/board): watch and step in from the browser.
