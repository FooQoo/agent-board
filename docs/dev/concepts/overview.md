# How Agent Board works

Start here. This page gives you the mental model: what Agent Board is for, what runs, where the data lives, and how one change travels from an agent to the browser. The other concept pages go deeper into each part.

## Names

**Agent Board** is the product, and `agboard` is its command. The same binary is the CLI and the web server.

## The agent's runtime and the board around it

An AI agent such as Claude Code or Codex runs inside its own runtime: the tools it can call, the context it holds, and the loop that drives it. That runtime decides how the agent works inside one session. It does not keep the plan, decide when a task is finished, or outlive the session.

Agent Board is a local task board shared by a person and the agents. It keeps the plan, the acceptance conditions that say when a task is finished, the history that lets the next session continue, and the results delivered for each task. The board never starts, stops, or supervises an agent, and it never touches the agent's processing: agents read their tasks with the `agboard` command and report on them themselves. When an agent needs the person, it asks in its own chat.

```mermaid
flowchart LR
    Agent["Agent chat"] -->|"reads, reports"| Board["Agent Board<br/>plan, conditions,<br/>history, results"]
    Person["Person"] --> Monitors["Board, phone, CLI"]
    Monitors --> Board
```

The board, the phone, and the `agboard` command read and write the same data through the same operations, so a rule holds the same way whichever one you use. [The work model in code](./work-model.md) lists those rules, where the code enforces each one, and which parts rely on the agent. The user's view of the model is in [The work model](../../guide/work-model.md).

## The big picture

Agent Board is a single Rust executable, `agboard`. It is the CLI that agents and people run, and the web server (`agboard serve`) that shows the board in a browser.

The data area (`.agent-board/` in the user's home directory, or `AGBOARD_HOME`) holds one SQLite database, `agboard.db`, and the shared folder `shared/`. The database keeps the state the board manages: projects, each task's lane, epics, settings, and folder bindings. The files keep what people and agents write: `TASK.md` (body, acceptance conditions, history), `EPIC.md`, attachments, and each project's `docs/`. Agents may edit `TASK.md` and `EPIC.md` directly, and the server notices. See [Saving and recovery](./saving-and-recovery.md#where-the-state-lives).

### Reading and writing data

```mermaid
flowchart LR
    CLI["CLI"] --> Data[("agboard.db<br/>and shared/")]
    Data <--> Serve["agboard serve"]
    Serve <--> Browser["Browser"]
```

Agents use commands such as `agboard add`, `mv`, `history add`, and `inventory`; people work in the browser or the CLI. Deletion and resets (`rm`, `init`) are for people. Every save takes the project's write lease and commits the database rows and the file writes as one change.

### Change notifications

The CLI notifies the server through `POST /api/notify`; direct file edits are detected through OS change events. The server reloads the changed project, and when the data a screen shows has changed, it sends `SSE: changed` with the changed resources. Browsers then read the Summary again and only the open details that changed. See [Change notifications](./notifications.md).

```mermaid
flowchart LR
    Edit["CLI or direct edit"] --> Serve["Server<br/>reload and compare"]
    Serve -->|"SSE changed"| Core["Browser data core"]
    Core -->|"GET summary"| Serve
    Core -->|"GET detail (NDJSON)"| Serve
```

### From a change to the screen

The server never sends the data itself in the notification. It sends the names of what changed. The browser then reads what it needs and keeps the result in a cache.

```mermaid
flowchart LR
    Data[("Board data")] --> Index["Index projection<br/>Summary and versions"]
    Index --> Cache[("Query cache<br/>Summary, Detail")]
    Cache --> Screen["Board, phone,<br/>detail panels"]
```

- **Summary.** Every card and list row is drawn from the project's Summary. It holds no body text, so the board loads quickly, and a change to one task does not re-read the bodies of the other tasks.
- **Detail.** The body, acceptance text, and history are read only when a card or an epic is opened. The browser stores each section by its version.
- **SSE.** One `changed` event names the tasks, epics, and facets that changed, with an `instanceId` and a `seq`. A gap in `seq`, or a new `instanceId`, tells the browser to drop its cache and read the Summary again.
- **Cache.** The browser keeps what it reads in a [TanStack Query](https://tanstack.com/query) cache. Data stays fresh until a change notification says otherwise, and a query that no screen shows is dropped after 30 minutes (a Summary) or 5 minutes (a Detail). A notification never updates the cache by itself: the browser marks the affected queries stale and reads the data again.

### Agents and the plugin

Agents learn how to use the board from the Agent Board plugin, which users install with the plugin commands of Claude Code and Codex. It is the only way Agent Board is distributed: its launcher downloads the `agboard` binary of the newest GitHub Release and looks for a newer one once a day. Its Skill tells the agent how to choose work and report it. Its hooks run on the agent's own events and never block it:

```mermaid
flowchart LR
    Agent["Agent chat"] -->|"SessionStart,<br/>PostToolUse"| Hook["agboard hook"]
    Hook -->|"progress table,<br/>inventory reminder"| Agent
    Agent -->|"chat events"| LampHook["agboard lamp hook"]
    LampHook -->|"state only"| Lamp["Lamp board"]
```

- **Progress hook.** `agboard hook` adds the progress table (the tasks the agent can pick up, with reminders) to the agent's context at session start and after tool calls, and about every 30 minutes an inventory reminder that asks the agent to take stock of the tasks in Doing in one `agboard inventory` call.
- **Lamp hook.** `agboard lamp hook` sends only the state of each chat to the server's Lamp board.

See [Agent integration](./agents.md).

### Lamp

The Lamp is a session status board of the Claude Code and Codex chats on this computer: one card per chat, showing whether it waits for the person, is done, or is working. It is separate from the task board and stores nothing in the database. The server keeps the cards in memory, fed by `POST /api/lamp/events` from the Lamp hook on this PC, and serves them with `GET /api/lamp/sessions` and the live feed `GET /api/lamp/stream`. When the server stops, it hands the cards to the next server through `lamp-board.json` in the data area.

```mermaid
flowchart LR
    Hook["agboard lamp hook"] -->|"POST events"| Board["Lamp board<br/>in memory"]
    Board -->|"GET sessions,<br/>SSE stream"| Screen["Lamp screen"]
    Board -->|"on stop"| File[("lamp-board.json")]
```

The implementation is in [Server and web UI](./server-and-ui.md#lamp), the privacy boundary in [Security model](./security.md#lamp), and the screen in [Lamp](../../guide/watch/lamp.md).

### Remote access

A phone reaches the board through Tailscale Serve, which forwards HTTPS from this machine's tailnet name to a dedicated loopback entrance inside `serve`. A 4-digit passcode made for each start, and registered devices, guard it. You start it from **Settings**, with `agboard setup remote`, or with `agboard serve --monitor tailscale`. The entrance uses the same index, file watcher, and notifications as local access. See [Remote access](./remote-access.md).

```mermaid
flowchart LR
    Phone["Phone on<br/>the tailnet"] --> TS["Tailscale<br/>Serve"]
    TS --> Entry["Entrance<br/>127.0.0.1"]
    Entry --> Shared["Shared index"]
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

- **Every operation names its project.** Projects are identified by an immutable ProjectId, and commands never guess the target from a selection. Folder bindings exist only to help the hook and `progress` find the right project.
- **A task is saved as a pair.** The task's record in `agboard.db` and its `TASK.md` are committed together under the project's write lease, so nobody ever sees one without the other. See [Saving and recovery](./saving-and-recovery.md).
- **The server is a cache, not an owner.** `serve` keeps an in-memory index for fast reads, but the database and the files decide. If the server is stopped, the CLI still works; when it starts again, it reads them. The hooks and `open` start a server when none runs, and a server started that way stops by itself after it has gone unused.

## Follow one change

### An agent moves a task

When an agent runs `agboard --project demo mv 12 doing --actor ai`:

1. The CLI resolves the project by name to its ProjectId.
2. It takes the project's write lease in `agboard.db`, waiting up to 5 seconds.
3. Under the lease it re-reads the latest task record and `TASK.md`, checks the rules (for example, that the task is not a draft or in the Backlog), and computes the new state and a history entry.
4. It saves the task's record and `TASK.md` together in one database transaction, applies the file write, then releases the lease.
5. If something actually changed, it reads `serve.json` and sends `POST /api/notify` to the running server. If no server runs, that is fine.
6. The server reloads the project, sees that the data changed, and sends SSE `changed` with the changed tasks and facets to every browser. Each browser reads the project's Summary again and re-fetches only the open details that changed.

### A person sends a task in the browser

1. The browser sends `POST /api/projects/{projectId}/tasks/{id}/send` with the write token embedded in the page.
2. The server checks Host, Origin, `Sec-Fetch-Site`, and the token before it reads anything.
3. Under the write lease it confirms that the task is still in the Backlog, moves it to Todo, appends the history entry, and commits the record and the file as one change.
4. The version changes, and every browser updates through SSE. An agent sees the task in its next progress table.

### An agent edits TASK.md directly

1. The editor writes the file. No lease is involved; the last save wins.
2. The server's file watcher receives an OS event and waits 200 ms for related events.
3. It reloads the project, re-evaluates automatic Done for eligible tasks, and, if the data changed, notifies browsers.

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
- [History and acceptance conditions](./history-and-decisions.md): history, results, and automatic Done.
- [Saving and recovery](./saving-and-recovery.md): locks, atomic saves, and failures.
- [Change notifications](./notifications.md): how a change reaches browsers.
- [Agent integration](./agents.md): the Skills, the hooks, the inventory reminder, and setup.
- [Server and web UI](./server-and-ui.md), [Remote access](./remote-access.md), and [Security model](./security.md).
- [Code map](../reference/code-map.md) when you need to find a file.
