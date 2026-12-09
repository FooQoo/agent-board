# How Agent Board works

Start here. This page gives you the mental model: what Agent Board is for, what runs, where the data lives, and how one change travels from an agent to the browser. The other concept pages go deeper into each part.

## Names

**Agent Board** is the product, and `agboard` is its command. Inside the code, the engine that runs work lives in `src/system/` (the SQLite database `agboard.db`, `RuntimeStore`, the scheduler, and the workspace leases), and the run operations in `src/server/runs/` connect the web server to it. When a page says "the runtime" or "runtime work", it means that part, not the whole product.

## The agent's runtime and the project around it

An AI agent such as Claude Code or Codex runs inside its own runtime: the tools it can call, the context it holds, and the loop that drives it. That runtime decides how the agent works inside one session. It does not decide what the work is, when it is finished, or when to ask a person, and it does not outlive the session.

Agent Board is the **project management** layer on top of it, shared by the agent and a person: the agent plans and reports, and the person answers. It keeps the plan, the acceptance conditions that say when a task is finished, the questions that stop the agent until a person answers, and the history that lets the next session continue. These live in files, outside any one agent, so a different agent or a new session can pick the work up where the last one stopped.

```mermaid
flowchart LR
    Agent["Agent runtime<br/>tools, context, loop"] --> Work["Agent Board<br/>plan, conditions,<br/>questions, history"]
    Work --> Monitors["Monitors<br/>board, phone, chat, CLI"]
    Person["Person"] --> Monitors
```

The board, the phone, the chat, and the `agboard` command are monitors for the same work model, places to watch, answer, and step in, not separate features. Each one reads and writes the same files through the same operations, so a rule holds the same way whichever monitor you use. [The work model in code](./work-model.md) lists those rules, where the code enforces each one, and which parts still rely on the agent. The user's view of the model is in [The work model](../../guide/work-model.md).

The rest of this page describes the implementation that carries the model.

## The big picture

Agent Board is a single Rust executable, `agboard`. The same binary is the CLI that agents and people run, and the web server (`agboard serve`) that shows the board in a browser.

There is no database. Every project lives as plain files in the shared area, `.agent-board/shared/` in the user's home directory (or under `AGBOARD_HOME`). Markdown holds what people and agents write: task bodies, acceptance conditions, history, and epic details. JSON holds the operational state: lanes, run states, and the project's questions and answers. Because the files are the source of truth, agents may also edit `TASK.md` and `EPIC.md` directly, and the server notices.

### Reading and writing data

The CLI and browser read and write the same local data. Task state is stored as one row per task in `agboard.db`; bodies, acceptance conditions, and history in `TASK.md`; and epic details in `EPIC.md`.

```mermaid
flowchart LR
    CLI["CLI"] --> Files[("Shared files")]
    Files <--> Serve["agboard serve"]
    Serve <--> Browser["Browser"]
```

Agents use commands such as `agboard add`, `mv`, and `state`; users work in the browser. Users run `rm` and `init` in the CLI for deletion and resets. `TASK.md` and `EPIC.md` can also be edited directly, and the server detects the changes. CLI saves use locks and temporary-file renames.

### Change notifications

The CLI notifies the server through `POST /api/notify`; direct file edits are detected through OS change events. The server reloads the changed project, and when the data a screen shows has changed, it sends `SSE: changed` with the changed resources. Browsers then read the Summary again and only the open details that changed.

```mermaid
flowchart LR
    Edit["CLI or direct edit"] --> Serve["Server<br/>reload and compare"]
    Serve -->|"SSE changed"| Core["Browser data core"]
    Core -->|"GET summary"| Serve
    Core -->|"GET detail (NDJSON)"| Serve
```

### From a change to the screen

The server never sends the data itself in the notification. It sends the names of what changed. The browser then reads what it needs, and keeps the result in a cache.

```mermaid
flowchart LR
    Files[("Shared files")] --> Index["Index projection<br/>Summary and versions"]
    Index --> Cache[("Query cache<br/>Summary, Detail")]
    Cache --> Screen["Board, monitor,<br/>detail panels"]
```

- **Summary.** Every card and list row is drawn from the project's Summary. It holds no body text, so the board loads quickly, and a change to one task does not re-read the bodies of the other tasks.
- **Detail.** The body, acceptance text, and history are read only when a card or an epic is opened. The browser stores each section by its version.
- **SSE.** One `changed` event names the tasks, epics, and facets that changed, with an `instanceId` and a `seq`. A gap in `seq`, or a new `instanceId`, tells the browser to drop its cache and read the Summary again.
- **Cache.** The browser keeps what it reads in a [TanStack Query](https://tanstack.com/query) cache. Data stays fresh until a change notification says otherwise, and a query that no screen shows is dropped after 30 minutes (a Summary) or 5 minutes (a Detail). A change never updates the cache from the notification alone: the browser marks the affected queries stale and reads the data again.

### A run from start to finish

The board starts every run. A person starts one with **Run now** or **Run epic**, or the board resumes one by itself after a stop (see [Automatic recovery](./agents.md#automatic-recovery)); nothing is connected by hand, and there is no connection code. The scheduler in `src/system/scheduler/` launches the agent's tool as a child process and, just before it does, opens a connection for that run and hands its secret to the child in `AGBOARD_CONNECTION_SECRET`. The connection lets the session write its own agent's cards and nothing else, and it is revoked when the process exits (see [Agents and connections](./agents.md#agents-and-connections)).

```mermaid
flowchart LR
    Person["Person<br/>Run now, Run epic"] --> Scheduler["Scheduler<br/>in serve"]
    Scheduler -->|"connection secret"| Session["Agent session<br/>provider CLI over ACP"]
    Session -->|"agboard commands"| Files[("Shared files")]
    Session -->|"output file"| Log["Run log stream"]
    Log --> Screen["Run log<br/>on the board"]
    Ask["Person<br/>Ask AI"] -->|"note"| Inbox[("Notes inbox<br/>of the card")]
    Inbox -->|"live, resume,<br/>hook, brief"| Session
```

- **Watching.** The session's output is written to a per-attempt file, and the server streams it to the board as provider-neutral events. A card that is already complete opens the same log read-only. See [The run log stream](./agents.md#run-log-stream).
- **Intervening.** A person steps in from the one request screen, Ask AI: a request to a card becomes a note in the card's inbox, and the board delivers it by the way that fits the card's state, or stops the run. See [Notes sent to a card](./agents.md#notes-to-a-card) and, for the screen, [Ask AI](../../guide/watch/editing.md#ask-ai).
- **Recovering.** The scheduler records each child's process id, so after a restart it finds and stops the processes left over (orphan collection), and the run resumes. See [Orphan collection](./agents.md#orphan-collection).
- **Finishing.** A card completes when its reserved results are delivered. See [Acceptance conditions and automatic Done](./history-and-decisions.md#acceptance-conditions-and-automatic-done).
- **Chat.** A person's own chat can also work the board through an approved orchestrator connection. See [The orchestrator connection](./agents.md#orchestrator-connection).

### Remote access

A phone browser reaches the board through an ngrok tunnel that runs inside `serve`. You start it from **Settings** or with `agboard serve --monitor ngrok`; the exact public Host and a 4-digit passcode made for each start guard it. The tunnel forwards to a dedicated loopback entry. That entry uses the same FileStore, file watcher, and notifications as local access. See [Remote access](./remote-access.md).

```mermaid
flowchart LR
    Browser["Phone browser"] --> Tunnel["ngrok<br/>tunnel"]
    Tunnel --> Entry["Monitor<br/>entry"]
    Entry --> Shared["FileStore"]
```

### Project docs

Each project also has a `docs/` folder for the user's own documents. It sits inside the project's folder but is kept apart from the board: it is not part of the `version`, and a change in it sends the SSE `docs` event, never `changed`. The browser only reads these files, through routes of their own; the user edits them in their own editor. See [Change notifications](./notifications.md#the-docs) and [Security model](./security.md#project-docs).

```mermaid
flowchart LR
    Browser["Docs dialog"] <--> Routes["Docs routes"]
    Routes <--> Docs[("docs/ folder")]
    Others["Editors, git, agents"] --> Docs
```

### Design principles

Three ideas run through the whole design:

- **Every operation names its project.** Projects are identified by an immutable ProjectId, and commands never guess the target from the working folder or a selection. Folder bindings exist only to help the hook find the right project.
- **A task is saved as a pair.** The task's record in `agboard.db` (state) and `TASK.md` (body, conditions, history) are committed together under a lock and one database transaction, so nobody ever sees one without the other. See [Storage and consistency](./saving-and-recovery.md).
- **The server is a cache, not an owner.** `serve` keeps an in-memory index for fast reads, but the files decide. If the server is stopped, the CLI still works; when it starts again, it reads the files. A command that needs the server (a wait, or a question that waits) starts it, and a server started that way stops by itself after it has gone unused.

## Follow one change

### An agent moves a task

When an agent runs `agboard --project demo mv 12 doing --actor ai`:

1. The CLI resolves the project by name to its ProjectId.
2. It takes the project's write lock (its write lease in `agboard.db`), waiting up to 5 seconds.
3. Under the lock it re-reads the latest task record and `TASK.md`, checks the rules (for example, that an AI may not move this task to Done while conditions are unmet), and computes the new state and a history entry.
4. It saves the task's record and `TASK.md` together in one database transaction, applies the file write, then releases the lock.
5. If something actually changed, it reads `serve.json` and sends `POST /api/notify` to the running server. If no server runs, that is fine.
6. The server reloads the project, sees that the data changed, and sends SSE `changed` with the changed tasks and facets to every browser. Each browser reads the project's Summary again and re-fetches only the open details that changed.

### A person answers a question in the browser

1. The browser sends `POST /api/projects/{projectId}/messages/answers` with the question ID and the chosen option or text, plus the write token embedded in the page.
2. The server checks Host, Origin, `Sec-Fetch-Site`, and the token before it reads any file.
3. Under the write lock it confirms that the question is still open, stores the reply in the question's record, appends history to each task that refers to the question, and commits these records and files as one change.
4. The version changes, browsers update through SSE, and a waiting `message ask` or `message wait` command wakes on the same SSE stream and reads its questions. It ends with the answers once none of its questions is open. `--no-wait` returns after saving and notifying.

### An agent edits TASK.md directly

1. The editor writes the file. No lock is involved; the last save wins.
2. The server's file watcher receives an OS event and waits 200 ms for related events.
3. It reloads the project, re-evaluates automatic Done for eligible tasks, and, if the data changed, notifies browsers and waiting agents.

## Development policies

### External services

When a design depends on an external service, such as an API, a hosted platform, or a third-party tool, settle what the service does before designing around it, because a wrong assumption surfaces only after the design is built on it.

1. List what is unknown about the service.
2. Read the service's documentation for each item.
3. If the documentation does not settle an item, confirm it with a small proof of concept against the real service.
4. Record what was confirmed, and how, in the design page.

## Where to go next

- [Follow your first change](../getting-started/first-change.md): trace one rule from the command to the file and its test.
- [Tasks and states](./tasks-and-states.md): what a task is and which states are valid.
- [History and decisions](./history-and-decisions.md): history, messages, and automatic Done.
- [Saving and recovery](./saving-and-recovery.md): locks, atomic saves, and failures.
- [Change notifications](./notifications.md): how a change reaches browsers and waiting agents.
- [Agent integration](./agents.md): connections, runs, notes, recovery, and epic runs.
- [Server and web UI](./server-and-ui.md), [Remote access](./remote-access.md), and [Security model](./security.md).
- [Code map](../reference/code-map.md) when you need to find a file.
