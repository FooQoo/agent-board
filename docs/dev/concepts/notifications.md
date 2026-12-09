# Change notifications

How a change in the files reaches browsers and waiting agents: versions, file watching, the change feed, the Summary and Detail reads, and Server-Sent Events.

## Versions

Every Summary has a `version`. It is a SHA-256 hash (first 16 bytes, in hexadecimal) of the parsed data, not of the raw file bytes, so the same content gives the same version after a restart. The Summary's `version` is also its `ETag`.

Each task has a hash of its summary fields and one version for each of its two Detail sections, `document` and `history`. Each epic has a hash of its summary fields and a version for its `document`. A client compares versions for equality only. Returning to earlier content can reproduce an earlier version, which is fine because a client only asks whether a version differs from the one it holds.

## From a file change to a notification

```mermaid
flowchart LR
  W[OS change event] --> Q[Per-project coalescing]
  N[POST /api/notify] --> Q
  S[serve finished a save] --> Q
  Q -->|200 ms after the last event| R[Reload that project]
  R --> D[Compare the parsed data with the last load]
  D -->|facets changed| F[Number the change set and send SSE changed]
  D -->|nothing the screens show changed| X[Send nothing]
```

1. `serve` resolves the data area once at startup and uses it until exit. It writes `serve.json` after it starts listening and removes it on exit. An automatic server removes it before it stops after going unused, so that no command connects to a server that is about to end (see [Server and web UI](./server-and-ui.md#stopping-by-itself)). `serve -d` on an automatic server rewrites only its `mode`.
2. It registers a recursive watcher on `shared/` before loading every project into its index. Events for dot-prefixed names, `.internal/`, and `README.md` are ignored. Events in a project's `docs/` folder are not board data: they go to the docs notice (see [The docs](#the-docs)) and never reload the project.

   The watcher uses the platform's file events (FSEvents on macOS). With `AGBOARD_WATCH=poll` it scans `shared/` every 100 ms instead. The tests use poll mode, because registering with FSEvents can take many seconds on a busy Mac; the embedded test servers pass it to `server::run_until_in` together with their data area, so they never set `AGBOARD_HOME`.
3. Events are coalesced per project for 200 ms. A rescan request from the watcher reloads every project.

   A request does not wait for that reload when the project's folder and the index disagree. The project list reads the files, so it names a project as soon as the CLI creates it. A request for a project whose folder exists but is not yet in the index reads that project into the index first, and a request for a project whose folder is gone answers `project_not_found` at once. The changes found by such a read are sent with the watcher's next reload.

   A reload reads under the project's write lock. When another writer holds that lock past the 5-second wait (`database_busy`), the reload reads nothing: the index keeps the project's last read as it was, so the board stays readable, and the watcher reads the project again 1 second later. Letting go of a lock changes no file, so no event would bring the reload back on its own. Only a project that was never read has nothing to keep, and its requests get an error until the retry reads it. A defect in the files is not retried this way; it stays an error until the files change (see [Saving and recovery](./saving-and-recovery.md)).
   A task folder that another program places in a project is read the same way. One the board has never saved is loaded only with at least one valid acceptance condition; until then it is listed in `problems`, and an approved orchestrator chat is told by its next hook (see [New task folders](./saving-and-recovery.md#new-task-folders)).
4. After a save that changed something, the CLI reads `serve.json` and sends `POST http://127.0.0.1:<port>/api/notify` over a plain TCP connection with a 300 ms budget, ignoring failure. Agents that edit files directly need not notify.
5. After a reload, the server compares the parsed data with the data before it. A save that changes nothing a Summary or Detail shows sends no event. A change set gets the next `seq` of this server run, and every open stream receives SSE `changed` with the changed resources and facets.

   A reload always reads the project's files again, even when they hash to the content version of the last read. The version cannot tell a read that mixed two states from a clean one: when a folder is deleted and written again while the read runs, the files can be back at the same version before the read finishes. A read that finds nothing new sends no event.

   Board state that lives in `agboard.db` has a fallback for a lost notification. Every board write bumps its project's row in `board_revisions` in the same transaction. One connection of the server checks SQLite's `data_version` every 200 ms; it changes whenever another connection commits, and reading it costs nothing until something was committed. When it changed, the server reads `board_revisions` and queues a reload, through the same 200 ms coalescing, for each project whose revision moved. The periodic summaries and the IDs of the messages set aside have their own counter, the key `<project id>/notify` in `board_revisions`; every write of either bumps it, and the board's counter is left alone. The follower tells the two keys apart (`target_of`): a plain `<project id>` key queues a reload of the project, and a `<project id>/notify` key announces only that the summaries changed, as the `messages` change below, with no reload. The first check is the baseline, and a commit that moves no revision, such as one of the run engine, reloads nothing (`src/business/store/watch/db.rs`). A missing database is waited for, never created.
6. The server finds file changes only by events. Its one check on an interval is the database's `data_version` above. The browser reads again only when a notification or a reconnect says so; the one exception is a screen that follows a live log, which reads on an interval while its tab is shown.

## Facets and change events

`changed` names the resources that changed and which parts of them:

```json
{"instanceId": "inst-5f3a", "seq": 42, "projectId": "…", "changes": [
  {"resource": "task", "id": 302, "facets": ["summary", "history"]},
  {"resource": "epic", "id": "EPIC-1", "facets": ["document"]},
  {"resource": "messages", "id": "…", "facets": ["summary"]},
  {"resource": "project", "id": "…", "facets": ["deleted"]}
]}
```

| Facet | Meaning |
| --- | --- |
| `summary` | Title, status, position, epic, pending question, and acceptance counts. |
| `request` | The question a task waits on changed: its derived `pendingRequestId` changed because a question was asked, answered, withdrawn, linked, or unlinked. It always comes with `summary`, and only a task has it. |
| `document` | The body and the acceptance condition text. |
| `history` | The history. |
| `deleted` | The resource is gone. A project has only `summary` or `deleted`. |
| `runState` | The card's derived run state or its reason changed (see [Derived run state](./tasks-and-states.md#derived-run-state)). Only a task has it. It comes from the server's scheduler sweep, not from a file change, and clients read the Summary again. |

Any change to a project's message records sends a `messages` change whose `id` is the project ID and whose only facet is `summary`; clients read the Summary again. A change of the [periodic summaries](../reference/files.md#periodic-summaries) or of the [messages set aside](../reference/files.md#messages-set-aside) sends the same `messages` change, without reloading the project: clients read the list of summaries again. These changes live in the database and are announced through the follower described in the [steps above](#from-a-file-change-to-a-notification), so they need no file event. Moving a task to the archive, or restoring it, is a `summary` change. A file that cannot be parsed changes `summary`, `document`, and `history` of its resource; `request` is added only when the request ID that can be read changed.

The `seq` grows by one for each `changed` within one `instanceId`. The `instanceId` is new at every server start, so a client can tell that `seq` began again.

## How clients use the Summary and Detail

A client keeps one Summary per project. The Summary is built from the index projection, so reading it reads no file. A request whose `If-None-Match` matches the `version` gets `304` with no body.

A Detail (a task's body and history, or an epic's document) is read only when a card or an epic is opened, and only for the sections the screen shows. The Detail arrives as NDJSON. The client commits it as a whole version only after the `complete` line, and discards a stream that ends without it. The document and the history of one task are separate sections of the cache, but they are read in one request when both are needed.

When a `changed` event arrives, the client does the following:

- It reads the Summary again for the project. A change of `document` or `history` of a Detail it holds asks for this too, because the Summary names the version of each section.
- It compares the new Summary with each cached Detail section. A section whose version differs is read again (only if a screen shows it; otherwise it is marked as outdated and read when it is opened), and only that section.
- It keeps the sections that the Summary shows unchanged.

A `changed` that arrives while the Summary is being fetched may describe a change the response does not include yet. The client fetches again if the response does not show that change: its `version` is the same as before, or there was no earlier Summary to compare with, as on the first load. It asks at most three times in all.

A client that sees a gap in `seq`, a new `instanceId`, or an event it does not know marks the Summary and the cached Details as outdated, then reads the Summary again; each Detail is then settled by comparing its version with the new Summary. A stream that has fallen too far behind gets `resync` (`{"instanceId", "seq"}`) instead of the events it missed, and the client does the same.

In the web UI the cache is a TanStack Query client, and a notification reaches it as an invalidation. The data core passes every `changed` event, and a reset or a reconnect as `null`, to the listeners of `subscribeChanges`. A read that is not the Summary or a Detail (the messages, the Docs file list, the saved settings) registers a `changedBy` check through `useReadQuery`: a matching event, or `null`, invalidates exactly that query. A reconnect always counts as a reset, because events may have been missed while the stream was down. How the web UI holds these invalidations while a panel is open is described in [Server and web UI](./server-and-ui.md#what-the-query-client-does-and-what-stays-custom).

## How agent waits use events

Question waits (`message ask` and `message wait`) use `src/agent/wait_engine.rs`. The caller supplies its condition and an optional monotonic deadline. The engine reads the fixed ProjectId before connecting, checks again after SSE `ready`, and evaluates again after each `changed` event. It ignores changes whose snapshot does not satisfy the caller's condition.

At startup, `serve` also deletes temporary files (`.<name>.tmp-*`, `.new-*`) older than one hour, never source files and never a file that a pending write intent still has to apply.

## Live updates

The board subscribes to `GET /api/events`, which carries every project. The phone screen is the same board app, so it subscribes to the same stream, on the PC and through the ngrok entrance. The stream sends:

- `ready` after subscribing, with the server's build ID. A page built from another web build reloads once its open operations end (see [Server and UI](./server-and-ui.md#how-the-web-ui-is-built)).
- `changed`, as described above.
- `resync` when the stream has fallen behind.
- A keep-alive every 15 seconds. A keep-alive does not fetch anything.
- `preferences` after a saved language or theme change.
- `mode` after a project's mode changes, including a change the CLI makes in another process. The stream compares the saved modes once a second (see [Project mode](../reference/web-api.md#project-mode)).
- `docs` on the board's stream only, after a change in a project's `docs/` folder (see [The docs](#the-docs)).

A connection that has sent nothing for 45 seconds is dropped and reopened, with growing pauses of 1, 2, 5, 10, and then 30 seconds. The browser lets go of the connection while its tab is hidden and opens it again when the tab becomes visible. The first read of a project waits until the connection reports `ready`, so a change made between the read and the subscription is not missed; after a reconnect, the cache is marked outdated and read again.

The desktop UI shows a disconnected state while the stream is down. Nothing polls for changes: a missed notification is caught when the connection opens again, which marks the cache outdated, or when the page reloads.

## Web Push delivery

The change feed also drives Web Push to the phones that subscribed (see [Web Push subscriptions](./remote-access.md#web-push-subscriptions) for how they subscribe). One task in `src/server/push_delivery/` follows the feed:

1. **Compare.** It keeps, per project, what each task showed at the last look (open questions, result versions, history entries). After a change it waits 600 ms for more saves of the same piece of work, reads the project from the index, and compares: a result version that was not there, a question that is now open, a history entry that was added. A task that appears is only followed; a card that is created does not announce itself. Archived tasks, drafts, and the guide's sample card never notify. The first look at start-up is the baseline, so nothing that was already on the board is announced.
2. **Choose.** Each event has a key that names the occurrence. Events are kept when the saved [notification settings](../reference/files.md#phone-notification-settings) switch their kind on. The events of one task in one look become one notification, the most important: a question, then a result, then a history entry. The keys of the others are recorded with it.
3. **Send.** For every device that has not had that event, the message `{title, body, url, tag}` is built (English or Japanese by the saved language): the card title as the title, and as the body the first sentence of the summary, question, or history entry (Markdown marks removed) cut to 40 characters, or what happened to the card when the event has no text, encrypted for the device, signed with the VAPID key, and posted to its push service. The link is on the public address: the result link for a result, the question link for a question, the history link for a history entry (which opens the card on its History tab), and the task link otherwise. Questions use `Urgency: high`. The `tag` and the `Topic` header come from the event key, so a later copy of the same event replaces the earlier one on the device and at the push service.
4. **Record.** The [ledger](../reference/files.md#push-delivery-ledger) gets an entry per device and key. An event with an entry is never sent to that device again. A 404 or 410 removes the subscription. A 429, a 5xx, or no answer is tried again after 1, 5, 30, and 120 minutes, five tries in all; anything else is given up.

**Periodic summaries.** A second task (`summary.rs`) checks every 30 seconds whether a window has ended. At each interval of the notification settings (a window ends on a clean boundary of the local clock: a multiple of the interval after local midnight, so every hour on the hour, and the boundaries do not depend on when the server started; the first window ends on the first boundary after the start and covers the interval before the start) it writes a [summary](../reference/files.md#periodic-summaries) of each project's results in the window (read from the task files, not the index, which lags a save by the watcher delay, so a result saved just before the window's end is always included) into the database, whatever the kinds say. When the `summary` kind is on and a window had results, it also sends one notification per device: the title is the window's times, the body is the number of results and the first three titles, and the link is the project link with `&messages=summary` (`/?project=<id>&messages=summary`), which opens the messages area on its summary tab. The ledger key is `summary:<project>:<id>`, so a summary is sent once to a device. A window closes for every project when it ends. A project that cannot be read (its files fail to load, or a task's record cannot be parsed, which would hide that task's results) or written is tried again on every check with the same window, and is left out of the later windows until it records that one. It never holds back the summaries of the other projects, and its next window starts where its newest stored summary ends, so no result is skipped (a project that recovered with nothing to write keeps the end of that window as the start of its next one). With the interval off, nothing is written or sent.

Nothing is sent while the remote connection is down, because the links need the public address; those events are recorded as `skipped` and are not sent later. The state is read when the task first sees the change as well as when it sends, so a change made while the connection was down is not sent after it comes back, and each delivery runs on its own task so a slow push service does not delay seeing the next change. The task never holds a lock on the board, and a failure in it (an unreadable ledger, a push service that does not answer) affects only the notification. The code is split by step: `events.rs` (compare and choose), `message.rs`, `webpush.rs` (RFC 8291 encryption and the RFC 8292 signature, tested against the RFC 8291 example), `transport.rs` (the one place that touches the network, a trait so tests use a fake; the real one follows no redirect, refuses an endpoint that is not a public HTTPS host name, and connects only to public addresses, so a host name that resolves to the PC's own network is refused), `ledger.rs`, `deliver.rs`, and `runtime.rs` (the task).

## The docs

The files in a project's `docs/` folder are the user's, not board data. Their changes travel apart from `changed`:

1. The watcher classifies a path under `projects/<id>/docs/` as that project's docs. Its events wait out the same 200 ms quiet period.
2. When the period ends, the server sends `docs` with `{"projectId": "…"}` on `GET /api/events`. It reads no file, changes no `version`, and takes no `seq`. When the platform lost events, or the stream fell behind, `projectId` is `null`: any project's docs may have changed.
3. Agent waits ignore it.

The Docs dialog reads the file list again on every `docs` for its project, and on every reopened stream. It reads the open file again only to compare its `revision`: a changed file is shown again with a notice, and a file gone from the list keeps its last content with a notice (see [Server and UI](./server-and-ui.md#the-docs-dialog)).
