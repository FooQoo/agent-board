# Code map

Where things live in the repository. For how the parts work together, read [How Agent Board works](../concepts/overview.md).

## Where the code lives

| Module | Responsibility |
| --- | --- |
| `main.rs` | Calls `cli::run()`. |
| `cli` | Arguments, commands, output formatting, and error display. |
| `business` | The business layer: the cards and what people and agents do with them. `store/` is the shared-area format and everything that reads or writes it, and the other modules hold the operations and rules of one part of the work each (`tasks/`, `epics/`, `results/`, `completion/`, `versions/`, `specs/`, `docs/`, `progress/`). See [Inside `business`](#inside-business). |
| `domain` | The types of the work model (lanes, run states, owners, drafts, results, projects, versions), input limits, the rules of the operations on cards (`rules/`: moving, sending, reporting a run state, and what an agent may change in a Done card), and the Lamp board (`lamp/`: the chats, the events that change them, and when a card leaves).<br>No I/O. |
| `foundation` | Parts that belong to no layer: the language the board writes its own sentences in and the saved language (`lang.rs`), the saved display preferences (`preferences/`), the owner-only writes of the app's own files (`storage.rs`), the opening of `agboard.db` for every layer (`database/`: the one schema `schema.sql`, `SCHEMA_VERSION`, the stamp checks, the connection settings, the read and write helpers, the app-level settings rows of `app_documents` in `documents.rs`, the hook rows of `app_hook_sessions` in `hook_sessions.rs`, and the write leases in `lease.rs`; a busy refusal maps to `database_busy`), the file locks (`lock.rs`: `lifecycle.lock`, `autostart.lock`), the processes (`process/`: telling a process from a later one that reuses its id, starting a child detached, stopping a process tree, and the stop and idle requests a command sends to the running server in `control.rs`; signals on unix in `unix.rs`, process handles and named events on Windows in `windows.rs`), what the local server and the commands that reach it share (`local_server.rs`), and the text helpers (`text/`: the top-level Markdown blocks of a body, plain titles, and the title of a result). |
| `server` | The axum app, API, SSE, write guards, embedded web assets, the remote entrance over Tailscale Serve (`monitor_connection/`), Web Push (`push_delivery/`), and Lamp (`lamp/`). |
| `agent` | The hooks an agent runs: the progress hook (`hook.rs`, with the `AGBOARD_PROGRESS` context in `board_context.rs`, what the hook already delivered in `hook_state.rs`, and its output in `hook_output.rs`), the 30-minute inventory reminder (`inventory.rs`), and the Lamp hook (`lamp/`). |
| `content_language` | The check that new agent text is in the board's saved language. |
| `brand`<br>`brand_file` | The product's names from `brand.toml`, as constants. |
| `skills` | The text of the `agboard` skill that `agboard skills` prints. |
| `autostart` | Starting the shared server when a command needs it: the check, `autostart.lock`, the detached `serve --auto` child (`spawn`), and the `autostart.paused` marker. |
| `interact` | Human confirmation (terminal detection, y/N), the notify client, and opening a board page in the browser (`browser`: the board address, when no browser is opened, and the platform's opener). |
| `setup` | Installs and updates the Agent Board plugin and prepares agent access to the data area. |
| `paths`<br>`lifecycle`<br>`clock`<br>`error` | Data area resolution, the `serve` lock, UTC time, and `CliError` (code, exit code, message, reason). |
| `plugin_hash` | The content hash of the plugin. |

### Dependency direction

The modules form layers. A module uses its own layer and the layers below it, never one above, and `tests/module_directions.rs` fails when one does.

```mermaid
flowchart LR
  E["Entrances<br>server, cli, agent"] --> B["Business<br>business,<br>content_language"]
  B --> D["domain"]
  D --> F["Foundation"]
```

| Layer | Modules |
| --- | --- |
| Entrances | `server`, `cli`, `agent`, and their helpers `setup`, `autostart`, `interact`, `skills` |
| Business | `business`, `content_language` |
| Domain | `domain` |
| Foundation | `foundation`, `brand`, `brand_file`, `clock`, `error`, `lifecycle`, `paths`, `plugin_hash` |

The three entrances reach the layers below them in the same way. `server` reads a request, calls an operation of `business`, and writes the answer. `cli` parses the arguments and calls the same operations, or the server's client helpers when a command needs the running server. `agent` is the hooks: the progress hook reads the progress table that `business::progress` builds, and the Lamp hook turns an agent's events into the events of `domain::lamp` and sends them to the server. None of the three holds a rule or a stored record of its own. All of them, and every layer, use the foundation for paths, locks, owner-only writes, time, the language, and `CliError`, and the foundation uses nothing else.

The run state of a card is what the agent reported with `agboard state` (or a person set on the board). `business::store::ops::run_state` stores it as given, so every reader (the server, `agboard ls`, `show`, `snapshot`, `progress`, and the hook) reads the card as its files hold it.

The entrances do not use one another, with these exceptions, listed in the test:

- `cli` uses `server` and `agent`: the command line starts the server (`serve`), calls its client helpers, and runs the hooks.
- `autostart` uses `server`: it starts the local server for `cli` and `agent`, and reads the server's `instance` and `idle` settings.

Inside a layer, `business::docs` uses the `layout` and `io` of `business::store` for its paths and read errors, and `business::store` takes only `DocsLocale` from `business::docs`, to choose the README of a new `docs/` folder. `interact::browser` asks `autostart` whether it runs in the `agboard` command line, and `server` uses `interact::browser` for the platform's opener of the Docs route. No module depends on `cli`: the coverage table of the reminders, which checks every command, is a test inside `cli` (`src/cli/nudge_coverage.rs`).

`domain` performs no I/O and uses only the foundation; `error` names lanes and run states as text, so it does not depend on `domain`. The operations of `business` and the entrances call the rules of `domain::rules` and keep only the reads, the locks, and the saves.

### Inside `business` {#inside-business}

The business layer holds the cards and what people and agents do with them, one module per part of the work. Every operation is a method of `FileStore` (`business/store/mod.rs`), so the entrances call one type whichever module the operation lives in.

| Module | Responsibility |
| --- | --- |
| `store/` | The shared-area format and everything that reads or writes it: paths, saving, validation, the index, and watching. Its `ops/` holds what the operations share (the project lock, the task pair saves in `save.rs`, the history entries in `history_event.rs`, and the text writes in `text.rs`), a run state (`run_state.rs`), images (`attachment.rs`), and whether the first-run guide was seen (`onboarding/`). `write_lease.rs` holds the board's write leases, one per project and one for the folder bindings. |
| `tasks/` | Creating, editing, archiving, restoring, and deleting a card, and the history entry an agent adds (`mod.rs`, `create.rs`, `edit.rs`, `archive.rs`, `delete.rs`); the draft flag (`draft.rs`); moving a card between lanes (`move_card.rs`); the person's send of Backlog tasks to Todo, one task or a whole epic (`send.rs`) or a selection (`send_group.rs`), in one save, where the CLI's `mv <id> todo` on a Backlog task ends too; what an AI card needs before it leaves the Backlog or starts (`ready.rs`); and the atomic creation of the simple-request API (`request_create.rs`). |
| `epics/` | Creating, editing, and deleting an epic, the epic of a task (`membership.rs`), and the default epics a project is offered once (`seed.rs`). |
| `results/` | Recording a result (`result.rs`, `result_record.rs`, `result_text.rs`), returning work done off the board to an existing card (`result_return.rs`, `result_return_rules.rs`), a person's acceptance check (`acceptance.rs`), the acceptance check an agent's move to Done passes first (`acceptance_check.rs`), and the gate that refuses a final result while a condition is unmet (`final_gate.rs`). |
| `completion/` | Automatic Done of an AI card: its final result is recorded, every planned result is delivered, and every acceptance condition is checked. |
| `versions/` | The project's release version, the versions it lists, and the planned version of a task or of every task of an epic (`mod.rs`, `names.rs`, `plan.rs`). `releases.rs` lists the versions from `docs/release/*.md` and creates a version's empty file, `release_notes.rs` issues the release-work card, and `release_doc.rs` and `release_text.rs` generate the release document. `store/frontmatter/planned.rs` reads and writes the `plannedVersion` key of `TASK.md`. |
| `specs/` | The commands of a reverse-spec job. `agboard spec scope` shows the scope from git metadata alone; `spec read` prints committed files within it; `spec check` verifies the evidence references of a draft. `mod.rs` resolves the feature, the entries, and builds the scope report; `repo.rs` is the shared part: the bound folder, the repository, the commit, and the tracked files with the include or exclude decision of each; `catalog.rs` finds the Feature Catalog in the Docs (front matter only); `rules.rs` decides from mode, path, and size whether a tracked file is included or excluded and why; `git.rs` runs the few read-only git calls (`rev-parse`, `ls-tree`, `status`, `cat-file blob`, `diff`) with a time limit and the file-system monitor of the repository configuration switched off, and no lazy fetch of missing objects; `read.rs` parses the targets, enforces the file and size caps, and cuts the line ranges; `check/` holds the draft check: `parse.rs` splits the draft into items with their line numbers, `refs.rs` finds the status tags and the `PATH:START-END#SYMBOL` references of one item, `report.rs` has the report types, and `mod.rs` verifies each reference against the commit. Content is read only from git objects at the commit, never from the working tree. `save.rs` is the one writer: `spec save` puts a draft that passes the check in place of the feature's spec file in the Docs, only over the revision the review started from, whole or not at all. `diff/` holds `spec diff`, which compares a saved spec with a newer commit: `mod.rs` reads the spec and its `source_commit` and sums up the outcome, `compare.rs` follows each reference through the changed paths, `hunks.rs` maps a line range through the `-U0` hunks of a file, `files.rs` lists the added and removed files of the entries and tests, `draft.rs` writes the optional draft of the update, and `model.rs` has the answer types. `src/cli/commands/spec/` (`mod.rs`, `scope.rs`, `read.rs`, `check.rs`, `save.rs`, `diff.rs`) and `src/cli/args/spec.rs` are the entrance. See [Preview what a current spec would cover](../../guide/reference/cli.md#spec-scope), [Read files at the commit](../../guide/reference/cli.md#spec-read), [Check a reverse-spec draft](../../guide/reference/cli.md#spec-check), [Save the reviewed current spec](../../guide/reference/cli.md#spec-save), and [Compare a saved spec with the code now](../../guide/reference/cli.md#spec-diff). |
| `docs/` | The project docs: path rules (`paths`), the shared types (`model`), the tree, file and image reads (`reader`), the revision of a file's content (`revision`), and the README placed in a new `docs/` folder (`templates`). |
| `progress/` | Builds the progress table shared by `agboard progress` and the hook (the next tasks, the final results still missing, the epics to close, and the narrowing to one version), and holds the reminders of what agents forget (`nudge/`: the rules, which read only the progress table). |

Inside `business/store`, the pieces you will touch most often are:

| Module | Responsibility |
| --- | --- |
| `model` | Persistent serde types (`deny_unknown_fields`, camelCase, `formatVersion`), and the task view callers receive (`task_view.rs`). |
| `layout` | Builds owned paths only from validated IDs.<br>Strings never become paths directly. |
| `frontmatter`<br>`history`<br>`validate` | Split body and frontmatter, parse acceptance and history, and validate files while keeping unknown keys. |
| `records` | Maps the record paths (`tasks/<id>/task.json`, `epics/<ID>/epic.json`) to rows of `board_tasks`, `board_epics`, and `board_project_docs`: `Kind::Task`, `Kind::Epic`, `Kind::Document` (the kinds are in `kind.rs`), `Record`, `records::ids`, `records::put`, `records::delete_board` (the task and epic records, when a project is emptied), `records::delete_all` (every kind, when a project is deleted), `task_doc`, `read_any`, and `task_bytes`. |
| `transaction` | Saves task and epic records and files together: one SQLite write transaction compares the expected old content, writes the task and epic rows, and records a file intent for each file; the intents are applied after the commit (`batch.rs`). |
| `reader` | Combines JSON and Markdown into snapshots and `problems`. |
| `projection` | The Summary of a project, built from a parsed snapshot, and the change sets between two projections. It holds the versions of each task and epic. |
| `detail_version` | The versions of the two Detail sections of a task and of an epic's document: hashes of the parsed content. The Detail stream itself is built in `server/detail.rs`. |
| `io` | Replace-by-rename saves. The locks are in `foundation/lock.rs`. |
| `file_intents` | File write intents in `agboard.db`: record one inside a transaction, apply it after the commit, roll pending ones forward, and read a pending file's bytes. Every save of `TASK.md` and the other files goes through it. |
| `project`, `project_rows`, `bindings` | Project create, rename, and delete; each project's row in `board_projects`; and folder bindings. |
| `notify` | The periodic summaries: the `board_summaries` rows (`rows.rs`), the IDs set aside (`set_aside.rs`), and the newest ten kept (`stock.rs`). |
| `index`, `watch` | The in-memory index inside `serve`, and OS event watching. |

Only the board saves write `agboard.db` outside `foundation/database/`, and `tests/write_boundaries.rs` fails when another module does.

### Inside `server`

Routers depend on shared modules rather than on each other:

| Module | Responsibility |
| --- | --- |
| `api/` | The board router (`router`, and `remote_router` for the remote entrance, without the local guards and the local-only routes of `local.rs`), its Host and write guards (`guards`), and its handlers grouped by route: pages, projects, tasks, task creation and edits, a person's acceptance check (`task_acceptance`), multipart, archive, task images, epics, epic images, versions and planned versions, the sends, summaries, onboarding, project docs (`docs/`: `tree`, `file_get`, `assets`, `open`), and the remote connection (`monitor_connections`). |
| `lamp/` | Lamp: the board of the agents' chats, kept in memory (`mod.rs`), and its routes (`routes.rs`): `POST /api/lamp/events` on the local entrance only, and the two reads `GET /api/lamp/sessions` and `GET /api/lamp/stream` on every entrance. When the server stops it saves the board to `lamp-board.json` in the data area, and the next server reads it back if it was saved within 10 minutes. The rules of the board are in `domain/lamp/`. |
| `monitor_connection/` | The remote connection over Tailscale Serve: the supervisor and its states (`lifecycle`, `restore`, `start`, `run`, `state`), the connector (`connector`, `tailscale`), the saved settings (`config`; the command line saves through `settings`), the public-address contract (`contracts/`), the loopback backend (`backend`), the registered devices (`devices`), the Web Push subscriptions and VAPID keys (`push`), and the entry checks that sit in front of the board (`router`, `entry`, with its `session` routes for the passcode unlock and its `push` routes). |
| `push_delivery/` | Web Push delivery of board changes (`events.rs`: compare what tasks showed before and after a change, and choose one notification per task; `message.rs`: the text and link; `webpush.rs`: RFC 8291 encryption and the RFC 8292 signature; `transport.rs`: the `PushTransport` trait and its `reqwest` implementation; `ledger.rs`: the `push_ledger` row; `deliver.rs`: sending and retrying; `runtime.rs`: the task that follows the change feed; `summary.rs`: the periodic summary schedule and its notification). See [Web Push delivery](../concepts/notifications.md#web-push-delivery). |
| `notification_settings/` | Which notifications the phone receives: the `notification_settings` row of `agboard.db` (`NotificationSettingsStore`), the kinds, the summary interval, and defaults, and the `GET` and `PUT` handling of `/api/notification-settings`. |
| `preferences/` | The `GET` and `PUT` handling of `/api/preferences` and the change notice. The saved language and color theme themselves, the `preferences` row of `agboard.db` (`PreferencesStore`), are in `foundation/preferences/`. |
| `refusal_text/` | The Japanese sentences of the reasons a page is refused with, and the matcher that picks one for an English reason. The layer `api/finish/refusal_lang` rewrites the reason of an error answer with them when the board is saved in Japanese. |
| `monitor_auth/` | The entrance's application sessions and CSRF tokens (`session`), the 4-digit passcode and its limit on wrong guesses (`passcode`), their header checks (`guard`), and constants such as the cookie name and 12-hour limit (`contracts`). |
| `guard` | Host, Origin, Sec-Fetch-Site and token checks for local writes. |
| `response`<br>`request` | The JSON error body, `CliError` to HTTP status mapping, and other shared responses; JSON bodies whose failures use that error body. |
| `store`<br>`acceptance` | Blocking file access, the index, and URL IDs for every router, and setting one acceptance condition as a person. |
| `web_assets`<br>`assets`<br>`pwa` | The embedded scripts and stylesheets of the board, its build ID, and the cacheable gzip or plain response; the board page, the logos, and the session token; the web app manifest and the service worker. |
| `contracts/` | The data layer's wire types: the Summary, the Detail NDJSON lines, and the `changed` event. The golden examples in `tests/fixtures/data-layer/` pin their shapes. |
| `launch`<br>`bind`<br>`idle`<br>`instance` | Starting one server and ending it (`launch`); listening and what a failure to listen means, with the port holder and the free-port fallback (`bind`); what counts as use and the idle stop of an automatic server (`idle`); telling whether another `agboard serve` runs, and cleaning up `serve.json` (`instance`). |
| `events.rs`<br>`change_feed.rs` | `GET /api/events`. The change feed numbers each change set of this server run (`seq`, with an `instanceId` for the run) and holds the events a stream has not yet sent. A stream that falls too far behind gets `resync`. |
| `summary_response.rs`<br>`api/summary.rs`, `api/detail.rs` | The Summary response with its `ETag`, and the Detail streams. |
| `detail.rs` | The data of one Detail stream, copied from a snapshot, and the NDJSON events built from it. Only the image headers are read from files. |
| `epic_order.rs` | The order of an epic's cards: its waves, then the cards no wave names. |

The main files and directories outside `src/` are:

- `build.rs`: embeds the built web UI and writes the asset tables and build IDs.
- `web/`: the Vite app. Its source in `web/src/` is split into `app/`, `pages/`, `features/`, and `shared/` (see [Where the web code lives](../concepts/server-and-ui.md#where-the-web-code-lives)).
- `src/foundation/text/markdown_blocks.rs`: splits a body into top-level Markdown blocks for the Detail stream. It does no I/O.
- `web/src/shared/model/`: the business types and rules that several features share (`types.ts` with `Task`, `Epic`, and `Project`, `lanes.ts`, `cardStatus.ts`, `openEndedEpic.ts`, `operations.ts`, `wire.ts`), and the attachment helpers (`messageAttachment.ts`). `web/src/shared/api/` keeps only the HTTP helpers and the failure types. Each feature's `index.ts` is the only way `app/` and `pages/` reach it.
- `web/src/shared/data/`: the data layer. `api/` holds the contract types and the Detail parser, `core/` the code that does not depend on React (the query client and its keys, the Summary and Detail readers, the change feed, the change scheduler, and the presentation gate), and `react/` the hooks the screens use: `useSummary`, `useTaskDetail`, and `useEpicDetail`, `useReadQuery` for the other reads, and `useWrite` for writes. See [Reading and updating data](../concepts/server-and-ui.md#reading-and-updating-data).
- `web/src/shared/lib/gesture/sortableDrag.ts`: the drag gesture and drop logic shared by every list that sorts cards across groups: the board's lanes and the waves of the epic editor. `cardSensors` (with `cardActivationConstraints` and `GRIP_CLASS`) gives the whole card as the draggable, a touch on the grip starts at once, and a touch elsewhere holds briefly so a swipe still scrolls. `dropPlacement` reads a finished drag as a group, an index among the other items of it, and whether the item stayed. Each sortable names its group with `useSortable({ group })` and each drop area with `data.group`.
- `web/src/features/epics/editor/`: the epic dialog. `waveModel.ts` holds the pure wave operations (`normalizeWaves`, `moveTask`, `moveWave`, `waveStatuses`), `EpicProgressList.tsx` the drag context and the drop handling, `WaveRow.tsx` a wave (its header, its handle, and its row of cards), `WaveTask.tsx` a card, and `useEpicEditor.ts` the editor state that saves `waves`. See [Order the work](../../guide/watch/epics.md#order-the-work).
- `web/src/shared/markdown/`: the Markdown renderer. `MarkdownBlocks` draws the blocks of a body and virtualizes a large one (`VirtualMarkdown.tsx`). `collectImages.ts` lists the images of one text, and `EnlargedImages.tsx` opens the enlarged view across them.
- `web/src/shared/lib/time/formatTime.ts`: the one place the web UI formats a time. `formatDateTime` gives `MM/DD HH:mm` in the viewer's time zone, with the year in front (`YYYY/MM/DD HH:mm`) for a time not in the current year; `formatTime` and `formatDay` give its two halves. The board, the history, the results, and the archive all use it, so no screen builds a date by hand.
- `web/src/shared/ui/lightbox/`: the enlarged view of a picture. `Lightbox` is the dialog frame (also used for diagrams), `ImageViewer` is the swipe viewer (its slides are `ZoomSlide`, driven by `useImageZoom` and `web/src/shared/lib/gesture/pinchZoom.ts`), and `ImageLightbox` joins the two. Its styles are in `web/src/shared/styles/lightbox.css`.
- `web/src/shared/ui/confirm-panel.tsx`, `swipe-row/`, and `drawer-gesture.ts`: the parts the confirmations, the sliding rows, and the sheets share. `ConfirmPanel` is every confirmation (sending from the Backlog, archiving, deleting): `kind="inline"` is the box inside a panel, and `kind="dialog"` or `kind="sheet"` puts it on a `Surface`; without a `closeLabel` the dialog has no close button, ignores a press outside, and starts the focus on Cancel. `SwipeRow` is the row a finger slides open to uncover tiles, on `useCardGesture`; the phone board's `SwipeableCard` and the archive list's `ArchiveSwipeRow` are built on it. With `narrows`, which `SwipeableCard` sets because its two tiles take a third of a phone's width, the row's body gives up the uncovered width instead of sliding, so the card's content stays in view; the other rows slide. `ownSwipeArea` keeps the presses of an area with its own sideways swipe inside a sheet, and `noDrawerPull` keeps a control in a sheet's top area from pulling it.
- `web/src/features/settings/`: the settings dialog (`ui/SettingsDialog.tsx`: the language, the theme row, and the rows other features add) and the color theme dialog it opens (`ui/ThemeDialog.tsx`, with the row in `ui/ThemeEntryRow.tsx` and the shared helpers in `ui/themeChoice.ts`). `web/src/shared/ui/settings-entry-row.tsx` is the row every entry shares.
- `web/src/features/notifications/settings/`: the "Notifications" row of the settings dialog and the dialog it opens, with its reads, saves, and the same kinds and defaults as the server.
- `web/src/features/connections/`: the remote connection dialog of the PC (the Tailscale settings, the phone address, and its QR code).
- `web/src/features/lamp/`: the Lamp screen. `api.ts` reads the board once and then follows its stream, `model.ts` parses the board and orders the cards, and `ui/LampBoard.tsx` with `ui/LampScreen.tsx` draws it. For the screen as users see it, see [Lamp](../../guide/watch/lamp.md).
- `web/src/shared/preferences/`: the saved language and color theme on the web side: the reads and saves, the browser's first-paint copy, and the `preferences` event. See [Server and web UI](../concepts/server-and-ui.md).
- `web/.storybook/`: Storybook configuration, synthetic fixtures, decorators, the MSW worker and its handlers for Stories, and support tests. UI Stories and coverage ledgers live beside the source they describe; see [Storybook setup and coverage](../getting-started/setup.md#storybook).
- `tests/`: Rust integration and CLI tests.
- `e2e/`: Playwright tests and the screenshot and video scripts.
- `docs/`: this documentation site.
- `plugins/agboard/`: the Agent Board plugin: the manifests, the thin entry of the `agboard` skill in `skills/agboard/`, the `remote` skill in `skills/remote/`, and the hooks of each agent in `hooks/` (the progress hook and the Lamp hook).
- `.agents/plugins/marketplace.json` and `.claude-plugin/marketplace.json`: the marketplace catalogs of Codex and Claude Code.

### Plugin setup and update

- `src/setup/`: `mod.rs` (the agents and options), `prepare.rs` (the read-only plan), `execute.rs` (carrying it out), and `report.rs` (the text and JSON result and the exit code). `plan.rs`, `codex.rs`, and `claude.rs` compute the settings changes, and `apply.rs` with `apply/files.rs` writes them with backups. `env.rs` resolves the paths, `agent_cli.rs` runs the agents' commands, `plugin.rs` installs the plugin from the marketplace, and `trust.rs` trusts the Codex hooks through `codex app-server`.
- `src/cli/commands/version.rs` and `src/cli/args/version.rs`: `agboard version ls|add|release`, and the version options shared by the other commands: `PlanArgs` (`--planned-version`, `--release-version`, `--unplanned` of `add`, `edit`, and `epic plan`) and `VersionFilterArgs` (`--version`, `--release-version`, `--unplanned` of `ls` and `progress`). The store operations are in `src/business/versions/mod.rs`; `progress::build_filtered` applies the filter after readiness is decided.
- `src/business/versions/release_text.rs` (with `release_text/render.rs`) and `src/business/versions/release_doc.rs`: the release document of a version (`agboard release doc`, `POST …/release-doc`). The first is pure: it groups the tasks (planned, verified, done without acceptance conditions, remaining, moved, read from the planned-version history entries in either language), writes the block between the `agboard:generated` markers, and splices it into a file. The second holds the project lock, reads the snapshot with archived tasks, and saves the file atomically after checking it did not change. `src/cli/commands/release.rs`, `src/cli/args/release.rs`, and `src/server/api/versions.rs` are the entrances.
- `src/cli/commands/setup.rs`: `agboard setup` and `agboard update`: the options, the agent choice, and the confirmation question. `setup_remote.rs` (with `setup_remote_tailscale.rs`) is `agboard setup remote` and the optional remote access step of `setup`; `remote.rs` is `agboard show remote`; `src/cli/run/remote.rs` runs both when no project store is needed. `src/server/monitor_connection/settings.rs` is the shared validation and storage of the saved remote settings.
- `src/business/progress/nudge/`: the reminders of what agents forget. `mod.rs` has the rule registry types, `rules.rs` and `state_rules.rs` the `RULES` list, and `cases.rs` (with `cases_lane.rs` and `cases_state.rs`) the test cases of every rule; `src/cli/nudge_coverage.rs` is the table that maps every command and progress field to its rules. See [Agents](../concepts/agents.md).
- `src/skills/`: the text of the `agboard` skill (`main.md`, `topics/`) that `agboard skills` prints.
- `src/plugin_hash.rs`, `src/setup/auto_update.rs`, and `src/setup/auto_update/`: the content hash of the plugin (computed by `build.rs`), and the hook's automatic update with its lock and record. `tests/plugin_auto_update.rs` and `tests/skills_command.rs` test them.
- `tests/setup.rs` and `tests/setup_plugin.rs`: setup and update against fake agent commands (`tests/support/fake_agents.rs`). `tests/plugin_layout.rs` checks the marketplace and plugin files and their versions.
- The board (`pages/board/ui/Lane.tsx`) and the phone monitor (`pages/monitor/components/MonitorLanes.tsx`) draw the Backlog as their first lane, with the selection mode and the send to Todo from `web/src/features/backlog/`. `web/src/features/tasks/lanes/` holds the lane overlay, the selection, and the lane writes that the phone screen uses.
- `pages/board/model/useLaneOverflow.ts`: how the board's four lanes share its width. It measures the lanes area and sets `data-fit` on it (`all`, `squeeze`, or `pair`, styled in `shared/styles/app.css`), shows the edge cue and its arrow button while lanes are scrolled out of view, and brings the open card's lane into view when a card opens or the detail panel changes the width. For the screen as users see it, see [The board](../../guide/watch/board.md#narrow-windows-and-phones).
- `web/src/pages/monitor/`: the phone screen. `View.tsx` composes the header, the lane tabs, the lanes, the Lamp screen, and the bottom bar (`components/PhoneNav.tsx` and `components/PhoneNavBar.tsx`: Board, Lamp, Archive, and Settings). `components/LaneTabs.tsx` is the tab bar with the counts, `components/MonitorLanes.tsx` is the lane carousel (`hooks/useLaneCarousel.ts` follows the finger, and `hooks/useLaneOverscroll.ts` reads a left swipe past the Done lane as the start of the archive selection and moves the lane with the finger, and `components/BulkArchiveTile.tsx` is the icon it uncovers), `components/SwipeableCard.tsx` with `web/src/shared/lib/gesture/useCardGesture.ts` is the hold-to-choose and slide-open gesture of a card (built on `web/src/shared/lib/gesture/useSideSwipe.ts`), `components/MonitorLaneDialogs.tsx` holds the archive confirmation of one card and opens the archive list, and `components/ArchiveListSheet.tsx` with `components/ArchiveSwipeRow.tsx` is that list (each row is the lane's `MonitorTask` card in a `.swipe-card`, and a left swipe opens Restore at once; `hooks/useArchiveSheet.ts` reads the archive while the list is open). `model/lanes.ts` holds the buttons a swipe shows. The lane order, the lanes' card order, the overlay that keeps what this phone saved on screen until the next read (`useLaneOverlay`), and the lane writes (`useLaneWrites`) belong to the cards and live in `web/src/features/tasks/lanes/`. `components/MonitorLanesScreen.tsx` composes the same parts for Storybook. `web/src/shared/viewport/stableHeight.ts` keeps the page height while the software keyboard is open.
- `scripts/release/` and `.github/workflows/release.yml`: the release archive, signing, notarization, and Formula (see [Build release](../getting-started/setup.md#build-release)).

### Hooks and agent commands

- `src/agent/hook.rs`: `agboard hook --agent claude|codex`, run on SessionStart and after each tool. It adds the progress table (`board_context.rs`) only when something changed since the last delivery (`hook_state.rs`, a row of `app_hook_sessions` keyed by `session_key.rs`), and never blocks. See [Hook and progress output](agent-output.md).
- `src/agent/inventory.rs`: the `AGBOARD_INVENTORY` reminder. About every 30 minutes per project, when the project has tasks in Doing, the hook asks the agent to take stock of them in one `agboard inventory` call. The time is one row of `app_hook_sessions` per project, shared by every session.
- `src/agent/lamp/`: `agboard lamp hook --agent claude|codex`. `mod.rs` reads an event on stdin and sends it to `POST /api/lamp/events`, printing nothing and always exiting 0; `contract.rs` is the common signal every agent is translated to; `shared.rs` reads the payload format Claude Code and Codex share; `claude.rs` and `codex.rs` are each agent's own part; and `records.rs` reads a chat's name from the agents' own files. Only a chat's name, its folder, a tool name, subagent kinds, and the state leave the hook. `src/cli/args/lamp.rs` holds the arguments, and `src/cli/run.rs` runs the hook before anything else.
- `src/cli/commands/add.rs` (with `src/cli/args/task.rs`): `agboard add`, and `add --batch`, which creates many planned tasks from one JSON file in order, after checking the whole file.
- `src/cli/commands/inventory.rs` (with `src/cli/args/inventory.rs`): `agboard inventory`, which applies many task updates in one call through the same operations as `mv`, `state`, `edit`, and `history`, after checking every item. See [Planned tasks and inventory](../../guide/delegate/inventory.md).
- `src/cli/commands/state.rs` and `src/business/store/ops/run_state.rs`: `agboard state <id> idle|running|paused`. The board stores the reported state as given.
- `src/cli/commands/decision.rs` (with `src/cli/args/decision.rs`): `agboard decision add`, which records in the task history a decision a subagent made in the user's place.

### Project docs

- `src/business/docs/`: paths, reads, and the README templates (`templates/README.en.md`, `templates/README.ja.md`).
- `src/server/api/docs/`: the four routes on the board router.
- `src/business/store/project.rs`: creates `docs/` with a new project (`create_project_with_docs`) and fills it in at startup (`ensure_docs_dirs`).
- `web/src/features/docs/`: the request client (`api/docsApi.ts`), the tree, the chosen file, and following changes on disk (`model/`), and the dialog (`ui/DocsDialogContainer.tsx`, `ui/shell/` for the frame and file list, `ui/document/` for the body pane, front matter, file viewer and MDX frame).
- `web/src/shared/markdown/frontmatter.ts` and `resolveRelativeImage.ts`: the front matter split and the relative image paths the dialog uses.
- `tests/docs_*.rs`: the Rust tests of the routes, reads, README, sandbox, and remote entrance.

### First-run guide

- `src/business/store/onboarding_state.rs`: the state file, which records only whether the guide was seen.
- `src/server/api/onboarding.rs`: the guide's two routes.
- `src/server/api/send.rs` and `src/server/api/draft_wire.rs`: the two send routes (a task and an epic), and the reading of the `draft` field of a request (`"human"` or `null`).
- `e2e/tests/app/onboarding.spec.ts`: the end-to-end tests.
- `web/src/app/dialogs/TaskPreviewDialog.tsx`: the task preview's server wiring: entering and leaving the draft, reading the card again, and the archived state.
- `web/src/app/model/useStreamSubscriptions.ts`: the change subscriptions that the previews and the Docs dialog follow.
- `e2e/tests/card/preview.spec.ts` and `e2e/tests/epic/preview.spec.ts`: the task preview's and the epic preview's end-to-end tests.

### Browser demo

- `web/src/app/development/mock-server/`: the sample-data server without Node APIs, shared by the sample-data mode, the demo, the unit tests, and Storybook. `sampleJa.ts` holds the Japanese text of the sample boards.
- `web/src/app/development/mocks/`: the MSW handlers over the sample-data server (`handlers.ts`, `request.ts`), shared by the demo, the sample-data mode, the unit tests, and Storybook (see [Mock handlers](../getting-started/setup.md#mock-handlers)). `start.ts` starts the demo or sample-data mode in the page, `browser.ts` starts its Service Worker, and `locale.ts` decides the starting language.
- `web/mock-browser.ts`: the Vite plugin of the `demo` and `mock` modes. It provides the sample data as a virtual module, serves or emits the worker script, and fills the page's placeholders.
- `web/demo-build.ts`: the `demo` mode's base path and output folder.
- `e2e/playwright.docs.config.ts` and `e2e/docs/`: the documentation site suite, run against the built site. See [Documentation and images](../docs-and-images.md#documentation-site).
- `e2e/playwright.demo.config.ts` and `e2e/demo/`: the demo suite, run against the built documentation site. See [The browser demo](../concepts/demo.md).

### End-to-end tests

- `e2e/helpers/agents/`: fake `claude` and `codex` commands that answer only the plugin commands of `agboard setup` and `agboard update`. `install.mjs` (typed by `install.d.mts`) writes them into a folder and returns the handle a spec uses; `plugin.mjs` holds the answers and `util.mjs` the shared pieces.
- `e2e/helpers/fixtures.ts`: the fixtures every test gets. `e2e/helpers/clock.mjs` holds `fixedInstant` and `pinClock`, which the specs and the capture scripts share. `e2e/scripts/lib/sample-board.mjs` builds the sample board for the capture scripts, and `e2e/scripts/lib/capture-step.mjs` names the capture and the element in a failure.
- `e2e/tests/board/`, `e2e/tests/card/`, and `e2e/tests/epic/`: the screen specs of the board (lanes, reorder and move, Backlog, bulk archive, live updates, projects, header menu, docs, planned versions), of a card's details and editing (acceptance conditions, drafts and previews, Markdown, attachments, history, the panel width), and of the epics (list, details and waves, editing, move). `e2e/helpers/board-ui.ts` has their lane, card, notice, and drag helpers, and `e2e/helpers/own-serve.ts` gives a spec a data area and a serve of its own for each test, which it can restart.
- `e2e/tests/settings/`, `e2e/tests/archive/`, and `e2e/tests/app/`: the screen specs of Settings (the theme and its storage failures, dialog focus, notifications, the language and theme shared across screens), of the archive (archiving, restoring and deleting, history, paging at the PC and phone widths), and of the whole app (the language, the first-run guide, `agboard setup`, a page that outlives a restart of its serve, and the request guard of the server (`protection.spec.ts`: the token and the Origin a write needs)). `e2e/helpers/settings-ui.ts` has the settings and theme dialog helpers, and `e2e/tests/card/history-files.spec.ts` checks the task files this version refuses.
- `e2e/tests/phone/`, `e2e/tests/remote/`: the screen specs of the phone screen (lanes and swipes, a held card's tiles, the Backlog selection, the Done lane's archive, the archive drawer, the bottom bar and its sheets, the safe area, the software keyboard on a phone and a tablet, the layout switch at 768px, the task drawer's update hold, result links, and the planned version) and of the remote entrance (the passcode, project switching, deep links, the PC connection dialog, and live updates). The phone specs use `e2e/helpers/phone.ts` (a data area and a serve of their own for each test with one project, and the finger helpers) and `e2e/helpers/keyboard.ts` (the stand-in for the iOS keyboard); the remote specs use `e2e/helpers/remote.ts`, which starts the phone entrance of `e2e/helpers/phone-entrance.mjs` over a data area holding the sample board. `e2e/tests/smoke/phone-entrance.spec.ts` is the one spec that runs in WebKit (the `webkit-iphone` project) and not in Chromium.

### Planned versions

- `web/src/features/versions/api/versions.ts`: the write requests.
- `web/src/features/versions/model/`: the project's versions from the Summary (`useProjectVersions.ts`).
- `web/src/features/versions/ui/`: the card tag, the header's version filter menu (`ReleaseVersionMenu.tsx`, wired by `HeaderReleaseVersion.tsx`), the task's planned-version field (`PlannedVersionPicker.tsx`, wired by `TaskPlanField.tsx`), the epic's field (`EpicPlanField.tsx`, wired by `EpicPlan.tsx`), the option rows, and the phone's `PlanContext.tsx`.
- `web/src/shared/ui/editor/planField.ts` and `usePendingPlan.ts`: the contract between an editor and a planned-version field.
- `web/src/app/useBoardVersions.tsx`: the PC board's card tag and header slot.
- `web/src/features/versions/model/useVersionFilter.ts`: the version filter state both the PC board and the phone screen use.
- `web/src/pages/monitor/model/planProject.ts`: the versions the phone's cards read their tag from.
- `web/src/app/development/mock-server/versions.ts`: the sample-data server's version routes.
- `e2e/tests/board/release-plan.spec.ts`: the end-to-end tests of the PC board; `e2e/tests/phone/release-plan.spec.ts` has the phone's.

## The brand

Every name the product goes by is written once, in `brand.toml` at the repository root: the product name, the command, the crate, the data folder, the environment variable prefix, the database file, the storage format, the HTTP header prefix, the generated-block mark, the plugin and marketplace, the repository, the Homebrew formula, the signing identifier, and the keychain service. Nothing else defines a name; the rest read it.

| Reader | How it reads the brand |
| --- | --- |
| `build.rs` | Passes each value to the compiler as `BRAND_<KEY>`. `src/brand.rs` turns them into constants and the macros `env_name!`, `header_name!`, and `id_name!`. |
| `web/index.html` and `web/vite.config.ts` | `web/brand.ts` fills `%BRAND_NAME%`, `%BRAND_SHORT_NAME%`, `%BRAND_ID%`, and `%BRAND_ENV_PREFIX%` in the page, and gives the server's placeholders their names. |
| Web code | `web/src/shared/brand.ts` exports `BRAND` and the helpers `storageKey`, `metaName`, and `headerName`. `i18n` fills `{{brand}}` in any text with the product name. |
| Plugin, marketplaces, `Cargo.toml`, `justfile`, docs site settings | `node scripts/brand/generate.mjs` writes them from `brand.toml`. Its `--check` mode fails when a file disagrees, and CI runs it. |
| Prose, tests, and docs | `node scripts/brand/check.mjs` fails when a tracked file holds a name of an earlier brand. `node scripts/brand/rename.mjs` rewrites those names in one pass after the definition changes. |

To rebrand, change the values in `brand.toml`, run `node scripts/brand/generate.mjs`, run `node scripts/brand/rename.mjs`, and read the diff. Code names, such as types and modules, carry no product name, so they stay as they are.

## Technology choices

<div class="technology-table">

| Purpose | Choice | Why |
| --- | --- | --- |
| Language | Rust (stable) | Types, ownership, and the compiler act as a harness for AI-written code. |
| CLI | clap (derive) | Standard subcommands, help, and validation. |
| Web server | axum<br>tokio | SSE and JSON APIs with little code. |
| File watching | notify 8.2 | FSEvents on macOS and ReadDirectoryChangesW on Windows. Events are coalesced on tokio without a separate debouncer. |
| Frontmatter | serde_yaml_ng 0.10 | `serde_yaml` is deprecated and `serde_yml` unmaintained. Unknown keys are kept as `Value`. |
| JSON, time, hashing | serde / serde_json<br>chrono<br>sha2 | Shared types for output and the API; UTC storage; content versions. |
| Other Rust crates | dirs<br>thiserror<br>getrandom<br>reqwest<br>toml_edit<br>rusqlite | Home directory, typed errors, random IDs and tokens, Web Push delivery, comment-preserving TOML edits in `setup`, and `agboard.db`. |
| UI | TypeScript<br>Vite<br>React | Typed UI state and API shapes. The build is embedded in the binary. |
| UI libraries | nuqs<br>shadcn/ui (Radix)<br>Tailwind CSS<br>lucide-react<br>i18next<br>@dnd-kit/react | URL state, accessible primitives, styling, icons, English and Japanese strings, drag and drop. |
| Markdown | react-markdown + remark-gfm<br>Milkdown Crepe 7.22<br>mermaid 12 | Rendering without raw HTML, WYSIWYG editing that round-trips to Markdown, strict-mode diagrams. |
| Tests | assert_cmd, predicates, tempfile<br>expectrl<br>Vitest, Testing Library<br>Playwright | CLI against temporary data areas, prompts in a pseudo-terminal, UI units and components, browser end to end. |
| Documentation | VitePress 1.6<br>mermaid 11 | A separate dependency tree in `docs/package.json`. |

</div>

Do not bulk-upgrade dependencies as part of an unrelated change. New dependencies resolve to compatible stable versions, pinned in `Cargo.lock` and `web/pnpm-lock.yaml`.
