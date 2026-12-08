# Code map

Where things live in the repository. For how the parts work together, read [How Agent Board works](../concepts/overview.md).

## Where the code lives

| Module | Responsibility |
| --- | --- |
| `main.rs` | Calls `cli::run()`. |
| `cli` | Arguments, commands, output formatting, and error display. |
| `business` | The business layer: the cards and what people and agents do with them. `store/` is the shared-area format and everything that reads or writes it, and the other modules hold the operations and rules of one part of the work each (`tasks/`, `epics/`, `decisions/`, `results/`, `completion/`, `versions/`, `specs/`, `docs/`, `progress/`). See [Inside `business`](#inside-business). |
| `domain` | The types of the work model (lanes, run states, owners, drafts, results, projects, versions), input limits, the run-state rule (`run_state.rs`), and the rules of the operations on cards (`rules/`: moving, sending, reporting a run state, what an agent may change in a Done card, and whether the board runs a card).<br>No I/O. |
| `foundation` | Parts that belong to no layer: the language the board writes its own sentences in and the saved language (`lang.rs`), the saved display preferences (`preferences/`), the owner-only writes of the app's own files (`storage.rs`), the file locks (`lock.rs`: `write.lock`, `lifecycle.lock`, `autostart.lock`), telling a process from a later one that reuses its id (`process.rs`), what the local server and the commands that reach it share (`local_server.rs`), and the text helpers (`text/`: the top-level Markdown blocks of a body, plain titles, and the title of a result). |
| `system` | The system layer: what runs the work. The run records in `agboard.db` (`store/`), the runs and their operations (`runs/`), the scheduler (`scheduler/`), the execution of a session (`execution/`), what a run holds (`resources/`), the git worktrees (`worktree/`), the cleanup after a run (`cleanup/`), the recovery ledger (`recovery.rs`), the run log (`run_log/`), the providers (`providers/`), the permission table (`permissions/`), and the sleep mode (`mode/`). See [Inside `system`](#inside-system). |
| `server` | The axum app, API, SSE, write guards, embedded web assets, the ngrok entrance, and the sweeps that run beside the server: the run states (`run_state_sweep.rs`), automatic recovery (`recovery/`), epic runs (`epic_run/`), finished runs (`finished_runs.rs`), quiet connections (`stale_runs.rs`), and worktrees (`worktree_sweep.rs`). The run operations (`runs/`) start, stop, and resume runs for every entrance. These sweeps and operations work on the server's state (`AppState`), so they stay in `server` and call the system layer. |
| `agent` | The hook and the question wait, the secret a session writes cards with (`connection_store.rs`), the notes the hook adds (`hook_notes.rs`), and the identity of an orchestrator chat (`orchestrator_identity/`). |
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
  E["Entrances<br>server, cli, agent"] --> S["System<br>system"]
  E --> B["Business<br>business,<br>content_language"]
  S --> B
  B --> D["domain"]
  D --> F["Foundation"]
```

| Layer | Modules |
| --- | --- |
| Entrances | `server`, `cli`, `agent`, and their helpers `setup`, `autostart`, `interact`, `skills` |
| System | `system` |
| Business | `business`, `content_language` |
| Domain | `domain` |
| Foundation | `foundation`, `brand`, `brand_file`, `clock`, `error`, `lifecycle`, `paths`, `plugin_hash` |

The business layer never uses the system layer. The run state of a card comes from `agboard.db`, so `business::store` reads a card as its files hold it (`FileStore::task`, `board`, `board_of`, and `all_snapshots`), and the card view in `system::runs::state::view` puts the derived run state on it. Everything that shows a card or acts on its run state reads it through the card view: the server, `agboard ls`, `show`, `snapshot`, and `progress`, the hook and the Stop hook, and the scheduler. The system layer reads the business layer and calls its operations; `system` changes a card only through the operations of `business`, and the run operations in `server/runs/` are where a board card becomes work in `agboard.db`.

The three entrances reach the layers below them in the same way. `server` reads a request, calls an operation of `business` or `system`, and writes the answer; it also runs the sweeps beside the server, which call `system::cleanup`, `system::recovery`, and `system::worktree`. `cli` parses the arguments and calls the same operations, or the server's client helpers when a command needs the running server. `agent` is the hook and the question wait: it reads the card view of `system::runs` and builds the progress context with `system::runs::board_context`. None of the three holds a rule or a stored record of its own. All of them, and every layer, use the foundation for paths, locks, owner-only writes, time, the language, and `CliError`, and the foundation uses nothing else.

What only an entrance knows, the entrance hands down. The command line gives the write guard the function that finds the secret a session writes with (`business::store::enter_session_writes`), and the server gives the approval of an orchestrator the check of whether the chat runs the board's work (`system::runs::runs_board_work`). The progress context a session is shown and the text a provider without a hook gets each turn are built in `system::runs` (`board_context.rs`, `turn_context.rs`), so the hook in `agent` and the server's run brief both use them without depending on each other.

The entrances do not use one another, with these exceptions, listed in the test:

- `cli` uses `server` and `agent`: the command line starts the server (`serve`) and runs the hook and the question wait.
- `autostart` uses `server`: it starts the local server for `cli` and `agent`, and reads the server's `instance` and `idle` settings.

One edge still crosses from the business layer to the system layer: the agent registry (`agents.json`) is still in `business::store::ops::assignment`, and it checks an agent's tool against `providers.json`, so `business` uses `system::providers` (the test allows that one part of `system`, and no other). It goes away when the registry moves to the system layer.

Inside a layer, `business::docs` uses the `layout` and `io` of `business::store` for its paths and read errors, and `business::store` takes only `DocsLocale` from `business::docs`, to choose the README of a new `docs/` folder. `interact::browser` asks `autostart` whether it runs in the `agboard` command line, and `server` uses `interact::browser` for the platform's opener of the Docs route. No module depends on `cli`: the coverage table of the reminders, which checks every command, is a test inside `cli` (`src/cli/nudge_coverage.rs`).

`domain` performs no I/O and uses only the foundation; `error` names lanes and run states as text, so it does not depend on `domain`. The operations of `business` and the entrances call the rules of `domain::rules` and keep only the reads, the locks, and the saves.

### Inside `business` {#inside-business}

The business layer holds the cards and what people and agents do with them, one module per part of the work. Every operation is a method of `FileStore` (`business/store/mod.rs`), so the entrances call one type whichever module the operation lives in.

| Module | Responsibility |
| --- | --- |
| `store/` | The shared-area format and everything that reads or writes it: paths, saving, validation, the index, and watching. It reads a card as its files hold it; the run state is put on it by the card view of `system::runs`. Its `ops/` holds what the operations share (the project lock, the task pair saves in `save.rs`, the history entries in `history_event.rs`, and the text writes in `text.rs`), and the operations not yet moved to their layer: the agent registry and connections (`assignment/`), a run state (`run_state.rs`), images (`attachment.rs`), and whether the first-run guide was seen (`onboarding/`). `session_secret.rs` holds where a session finds its connection secret and where an orchestrator chat keeps its own. |
| `tasks/` | Creating, editing, archiving, restoring, and deleting a card, and the history entry an agent adds (`mod.rs`); moving a card between lanes (`move_card.rs`); the person's send of Backlog tasks to Todo, one task or a whole epic (`send.rs`) or a selection (`send_group.rs`), in one save, where the CLI's `mv <id> todo` on a Backlog task ends too; what an AI card needs before it leaves the Backlog or starts (`ready.rs`); and the atomic creation of the simple-request API (`request_create.rs`). |
| `epics/` | Creating, editing, and deleting an epic, and the epic of a task (`membership.rs`). |
| `decisions/` | Messages: asking, answering, notices, approvals, sending and accepting requests, withdrawing, linking a question to tasks, and reading. `record/` is the message files themselves: the question and request models (`model.rs`), reading and writing `QA.md` (`codec.rs`), the rules a file must meet (`check.rs`), where messages live and how they are read (`store.rs`), the state derived for tasks (`derive.rs`), the kinds of question (`kind.rs`), and the views callers receive (`view.rs`). `message.rs` is the common shape of questions and requests (`Message`, the `MessageSource` trait, and the `Question` and `Request` types) and the `messages` list of the Summary. |
| `results/` | Recording a result (`result.rs`, `result_record.rs`), returning work done off the board to an existing card (`result_return.rs`, `result_return_rules.rs`) and the user's approval of one report to a protected card (`result_return_grant.rs`), a person's acceptance check (`acceptance.rs`), the acceptance check an agent's move to Done passes first (`acceptance_check.rs`), and the gate that holds a final result while a condition is unmet (`final_gate.rs`, `final_gate_answer.rs`). |
| `completion/` | Automatic Done of an AI card: its final result is recorded, every planned result is delivered, and every acceptance condition is checked. |
| `versions/` | The project's release version, the versions it lists, and the planned version of a task or of every task of an epic (`mod.rs`, `names.rs`, `plan.rs`). `releases.rs` lists the versions from `docs/release/*.md` and creates a version's empty file, `release_notes.rs` issues the release-work card, and `release_doc.rs` and `release_text.rs` generate the release document. `store/frontmatter/planned.rs` reads and writes the `plannedVersion` key of `TASK.md`. |
| `specs/` | The commands of a current-spec job. `agboard spec scope` shows the scope from git metadata alone; `spec read` prints committed files within it; `spec check` verifies the evidence references of a draft. `mod.rs` resolves the feature, the entries, and builds the scope report; `repo.rs` is the shared part: the bound folder, the repository, the commit, and the tracked files with the include or exclude decision of each; `catalog.rs` finds the Feature Catalog in the Docs (front matter only); `rules.rs` decides from mode, path, and size whether a tracked file is included or excluded and why; `git.rs` runs the few read-only git calls (`rev-parse`, `ls-tree`, `status`, `cat-file blob`) with a time limit and the file-system monitor of the repository configuration switched off, and no lazy fetch of missing objects; `read.rs` parses the targets, enforces the file and size caps, and cuts the line ranges; `check/` holds the draft check: `parse.rs` splits the draft into items with their line numbers, `refs.rs` finds the status tags and the `PATH:START-END#SYMBOL` references of one item, `report.rs` has the report types, and `mod.rs` verifies each reference against the commit. Content is read only from git objects at the commit, never from the working tree. `save.rs` is the one writer: `spec save` puts a draft that passes the check in place of the feature's spec file in the Docs, only over the revision the review started from, whole or not at all. `src/cli/commands/spec/` (`mod.rs`, `scope.rs`, `read.rs`, `check.rs`, `save.rs`) and `src/cli/args/spec.rs` are the entrance. See [Preview what a current spec would cover](../../guide/reference/cli.md#spec-scope), [Read files at the commit](../../guide/reference/cli.md#spec-read), [Check a current-spec draft](../../guide/reference/cli.md#spec-check), and [Save the reviewed current spec](../../guide/reference/cli.md#spec-save). |
| `docs/` | The project docs: path rules (`paths`), the shared types (`model`), the tree, file and image reads (`reader`), the revision of a file's content (`revision`), and the README placed in a new `docs/` folder (`templates`). |
| `progress/` | Builds the progress table shared by `agboard progress` and the hook, and holds the reminders of what agents forget (`nudge/`: the rules, and the progress table and Stop hook readers that run them). |

Inside `business/store`, the pieces you will touch most often are:

| Module | Responsibility |
| --- | --- |
| `model` | Persistent serde types (`deny_unknown_fields`, camelCase, `formatVersion`). |
| `layout` | Builds owned paths only from validated IDs.<br>Strings never become paths directly. |
| `frontmatter`<br>`history`<br>`validate` | Split body and frontmatter, parse acceptance and history, and validate files while keeping unknown keys. |
| `transaction` | Saves and recovers the `task.json`/`TASK.md` pair with a durable journal, and saves several files together with the batch journal (`batch.rs`). |
| `reader` | Combines JSON and Markdown into snapshots and `problems`. |
| `projection` | The Summary of a project, built from a parsed snapshot, and the change sets between two projections. It holds the versions of each task and epic. |
| `detail_version` | The versions of the two Detail sections of a task and of an epic's document: hashes of the parsed content. The Detail stream itself is built in `server/detail.rs`. |
| `io` | Replace-by-rename saves. The locks are in `foundation/lock.rs`. |
| `project`, `bindings` | The project catalog and folder bindings. |
| `index`, `watch` | The in-memory index inside `serve`, and OS event watching. |

### Inside `system` {#inside-system}

The system layer runs the work: it keeps the run records, decides what runs, runs the provider's session, and gives back what a run held. Each module is named for its role.

| Module | Responsibility |
| --- | --- |
| `store/` | `RuntimeStore` over `agboard.db` (`mod.rs`), its one schema (`schema.sql`), the records it keeps (`model.rs`, `contracts.rs`), the document hashes (`documents.rs`), the shared handle of the server (`host.rs`, `RuntimeHost`), and the conversion of its failures to `CliError` (`cli_error.rs`). Only the system layer writes the database, and `tests/write_boundaries.rs` fails when another module does. |
| `runs/` | The records of runs and the operations on them: the board run of a card (`board_runs.rs`, `board_run_register.rs`, `board_run_stop.rs`, `board_resume.rs`), the planning run of a request (`board_run_requests.rs`, `board_run_implement.rs`), the run of an epic (`epic_runs.rs`), who owns a run (`run_owner.rs`), every run of a card with its output files (`card_runs.rs`), whether a chat runs the board's work (`board_process.rs`), the progress context a session is shown (`board_context.rs`), the text a provider without a hook gets with each message (`turn_context.rs`), the usage each attempt reported (`usage.rs`, kept in `attempt_usage` by `usage/store.rs`, and turned into the JSON the API and the CLI share by `usage/view.rs`), and the derived run state with the card view that puts it on the cards readers see (`state/`, with `state/view.rs`). |
| `scheduler/` | When work runs, with which agent, and how many at once: the queue, the per-agent session limits, the workspace reservations, the claims of runs, and the retries. See [The scheduler and the execution layer](../concepts/agents.md#scheduler-and-execution). |
| `execution/` | Runs what the scheduler claimed: the worker `CliProviderAdapter`, the provider processes, the ACP client in `acp/`, the live channel, the attempt logs, and the collection of left-over processes in `worker/orphan.rs`. |
| `resources/` | What a run holds and the one place each holding is allocated and released: the session slot, the workspace reservation, the connection, and the card's worktree (see [What a run holds](../concepts/agents.md#run-resources)). |
| `worktree/` | The git worktrees of cards and epic runs, and the project a folder works on, a card's worktree included (`folders.rs`). |
| `cleanup/` | The one way a run is ended from outside the worker: `fate.rs` judges whether a card or an epic is done, archived, or deleted and how its run ends, `finish.rs` closes the work item, and `purge.rs` forgets the rows of deleted owners. |
| `recovery.rs` | The ledger of automatic recovery (`board_recovery`). The bounds and the steps are in `server/recovery/`. |
| `run_log/` | The provider-neutral run log (`acp.rs`, `claude.rs`, `codex.rs`, with `notes.rs` for the notes a person typed), and what a log stream needs to know about one work item (`source.rs`). |
| `providers/` | The registry of external ACP providers (`providers.json`, its parsing, and its checks), and our own ACP agents (`acp_agent/`, started with the internal arguments `acp codex` and `acp claude`). |
| `permissions/` | What a session the board started may do: the Claude Code policy and its allow-list (`mod.rs`, `rules.rs`), the user's settings in `agent-policy.json` (`user.rs`), and the network and subagent switches of a Codex session (`codex_network.rs`, `subagents.rs`). The answers to a provider's permission requests are in `execution/acp/` (`policy.rs`, `deny.rs`). |
| `mode/` | The sleep mode of a project, stored in `.internal/modes.json`, and its daily window (`schedule.rs`). |

Inside `server`, routers depend on shared modules rather than on each other:

| Module | Responsibility |
| --- | --- |
| `api/` | The board router (`router`, and `remote_router` for the ngrok entrance, without the local guards and local-only routes), its Host and write guards (`guards`), and its handlers grouped by route: pages, projects, tasks, task edits, a person's acceptance check (`task_acceptance`), multipart, archive, task images, epics, epic images, project docs (`docs/`: `tree`, `file_get`, `assets`, `open`), and the remote connection (`monitor_connections`). |
| `monitor_connection/` | The ngrok remote connection: the supervisor and its states (`lifecycle`, `restore`, `start`, `run`), the saved settings (`config`; the command line saves through `settings`), the token and its secure storage (`token`, `keychain`), the public-address contract and the ngrok endpoint, opened without a Traffic Policy (`contracts/`), the ngrok session (`backend`), and the entry checks that sit in front of the board (`router`, `entry`, with its `session` routes for the passcode unlock). |
| `notification_settings/` | Which notifications the phone receives: `notification-settings.json` in the internal area (`NotificationSettingsStore`), the kinds, the summary interval, and defaults, and the `GET` and `PUT` handling of `/api/notification-settings`. |
| `preferences/` | The `GET` and `PUT` handling of `/api/preferences` and the change notice. The saved language and color theme themselves, `preferences.json` in the internal area (`PreferencesStore`), are in `foundation/preferences/`. |
| `refusal_text/` | The Japanese sentences of the reasons a page is refused with, and the matcher that picks one for an English reason. The layer `api/finish/refusal_lang` rewrites the reason of an error answer with them when the board is saved in Japanese. |
| `monitor_auth/` | The entrance's application sessions and CSRF tokens (`session`), the 4-digit passcode and its limit on wrong guesses (`passcode`), their header checks (`guard`), and constants such as the cookie name and 12-hour limit (`contracts`). |
| `guard` | Host, Origin, Sec-Fetch-Site and token checks for local writes. |
| `response`<br>`request` | The JSON error body, `CliError` to HTTP status mapping, and other shared responses; JSON bodies whose failures use that error body. |
| `store`<br>`qa`<br>`acceptance` | Blocking file access, the index, and URL IDs for every router; reading messages, saving answers, and sending and withdrawing requests (`messages.rs`; `api/messages.rs` holds the board's handlers), and setting one acceptance condition as a person. |
| `web_assets` | The embedded scripts and stylesheets of the board, its build ID, and the cacheable gzip or plain response. |
| `contracts/` | The data layer's wire types: the Summary, the Detail NDJSON lines, and the `changed` event. The golden examples in `tests/fixtures/data-layer/` pin their shapes. |
| `launch`<br>`bind`<br>`idle` | Starting one server and ending it (`launch`); listening and what a failure to listen means, with the port holder and the free-port fallback (`bind`); what counts as use and the idle stop of an automatic server (`idle`). |
| `change_feed.rs` | Numbers each change set of this server run (`seq`, with an `instanceId` for the run) and holds the events a stream has not yet sent. A stream that falls too far behind gets `resync`. |
| `summary_response.rs`<br>`api/summary.rs`, `api/detail.rs`, `api/detail/run.rs` | The Summary response with its `ETag`, the Detail streams, and the `run` event a task Detail carries for the run button. |
| `detail.rs` | The data of one Detail stream, copied from a snapshot, and the NDJSON events built from it. Only the image headers are read from files. |

The main files and directories outside `src/` are:

- `build.rs`: embeds the built web UI and writes the asset tables and build IDs.
- `web/`: the Vite app. Its source in `web/src/` is split into `app/`, `pages/`, `features/`, and `shared/` (see [Where the web code lives](../concepts/server-and-ui.md#where-the-web-code-lives)).
- `src/foundation/text/markdown_blocks.rs`: splits a body into top-level Markdown blocks for the Detail stream. It does no I/O.
- `web/src/shared/model/`: the business types and rules that several features share (`types.ts` with `Task`, `Epic`, and `Project`, `lanes.ts`, `cardStatus.ts`, `openEndedEpic.ts`, `agents.ts`, `providers.ts`), and the few calls they share (`messageRequest.ts`, `messageAttachment.ts`). `web/src/shared/api/` keeps only the HTTP helpers and the failure types. Each feature's `index.ts` is the only way `app/` and `pages/` reach it.
- `web/src/shared/data/`: the data layer. `api/` holds the contract types and the Detail parser, `core/` the code that does not depend on React (the query client and its keys, the Summary and Detail readers, the change feed, the change scheduler, and the presentation gate), and `react/` the hooks the screens use: `useSummary`, `useTaskDetail`, and `useEpicDetail`, `useReadQuery` for the other reads, and `useWrite` for writes. See [Reading and updating data](../concepts/server-and-ui.md#reading-and-updating-data).
- `web/src/shared/lib/gesture/sortableDrag.ts`: the drag gesture and drop logic shared by every list that sorts cards across groups: the board's lanes and the waves of the epic editor. `cardSensors` (with `cardActivationConstraints` and `GRIP_CLASS`) gives the whole card as the draggable, a touch on the grip starts at once, and a touch elsewhere holds briefly so a swipe still scrolls. `dropPlacement` reads a finished drag as a group, an index among the other items of it, and whether the item stayed. Each sortable names its group with `useSortable({ group })` and each drop area with `data.group`.
- `web/src/features/epics/editor/`: the epic dialog. `waveModel.ts` holds the pure wave operations (`normalizeWaves`, `moveTask`, `moveWave`, `waveStatuses`), `EpicProgressList.tsx` the drag context and the drop handling, `WaveRow.tsx` a wave (its header, its handle, and its row of cards), `WaveTask.tsx` a card, and `useEpicEditor.ts` the editor state that saves `waves`. See [Order the work](../../guide/watch/epics.md#order-the-work).
- `web/src/shared/markdown/`: the Markdown renderer. `MarkdownBlocks` draws the blocks of a body and virtualizes a large one (`VirtualMarkdown.tsx`). `collectImages.ts` lists the images of one text, and `EnlargedImages.tsx` opens the enlarged view across them.
- `web/src/shared/lib/time/formatTime.ts`: the one place the web UI formats a time. `formatDateTime` gives `MM/DD HH:mm` in the viewer's time zone, with the year in front (`YYYY/MM/DD HH:mm`) for a time not in the current year; `formatTime` and `formatDay` give its two halves. The board, the history, the results, the messages, the run log, and the archive all use it, so no screen builds a date by hand.
- `web/src/shared/ui/lightbox/`: the enlarged view of a picture. `Lightbox` is the dialog frame (also used for diagrams), `ImageViewer` is the swipe viewer (its slides are `ZoomSlide`, driven by `useImageZoom` and `web/src/shared/lib/gesture/pinchZoom.ts`), and `ImageLightbox` joins the two. Its styles are in `web/src/shared/styles/lightbox.css`.
- `web/src/shared/ui/confirm-panel.tsx`, `swipe-row/`, and `drawer-gesture.ts`: the parts the confirmations, the sliding rows, and the sheets share. `ConfirmPanel` is every confirmation (starting out of order, sending from the Backlog, archiving, deleting): `kind="inline"` is the box inside a panel, and `kind="dialog"` or `kind="sheet"` puts it on a `Surface`; without a `closeLabel` the dialog has no close button, ignores a press outside, and starts the focus on Cancel. `SwipeRow` is the row a finger slides open to uncover tiles, on `useCardGesture`; the phone board's `SwipeableCard`, the archive list's `ArchiveSwipeRow`, and the Messages list's `SwipeTrash` are built on it. `ownSwipeArea` keeps the presses of an area with its own sideways swipe inside a sheet, and `noDrawerPull` keeps a control in a sheet's top area from pulling it.
- `web/src/features/settings/`: the settings dialog (`ui/SettingsDialog.tsx`: the language, the theme row, and the rows other features add) and the color theme dialog it opens (`ui/ThemeDialog.tsx`, with the row in `ui/ThemeEntryRow.tsx` and the shared helpers in `ui/themeChoice.ts`). `web/src/shared/ui/settings-entry-row.tsx` is the row every entry shares.
- `web/src/features/notifications/settings/`: the "Notifications" row of the settings dialog and the dialog it opens, with its reads, saves, and the same kinds and defaults as the server.
- `web/src/features/project-mode/`: the sleep schedule in the settings dialog (`ui/ModeSection.tsx`) and the header's **Sleep** chip (`ui/ModeIndicator.tsx`), with the reads and saves of `/api/projects/{id}/mode` (`api.ts`) and the page's copy that the `mode` event keeps current (`store.ts`). `web/src/app/modeSlot.tsx` places them in the board and the phone screen.
- `web/src/shared/preferences/`: the saved language and color theme on the web side: the reads and saves, the browser's first-paint copy, and the `preferences` event. See [Server and web UI](../concepts/server-and-ui.md).
- `web/.storybook/`: Storybook configuration, synthetic fixtures, decorators, the MSW worker and its handlers for Stories, and support tests. UI Stories and coverage ledgers live beside the source they describe; see [Storybook setup and coverage](../getting-started/setup.md#storybook).
- `tests/`: Rust integration and CLI tests.
- `e2e/`: Playwright tests and the screenshot and video scripts.
- `docs/`: this documentation site.
- `plugins/agboard/`: the Agent Board plugin: the manifests, the thin entry of the `agboard` skill in `skills/agboard/`, the `remote` skill in `skills/remote/`, and the Hook of each agent in `hooks/`.
- `.agents/plugins/marketplace.json` and `.claude-plugin/marketplace.json`: the marketplace catalogs of Codex and Claude Code.

### Plugin setup and update

- `src/setup/`: `mod.rs` (the agents and options), `prepare.rs` (the read-only plan), `execute.rs` (carrying it out), and `report.rs` (the text and JSON result and the exit code). `plan.rs`, `codex.rs`, and `claude.rs` compute the settings changes, and `apply.rs` with `apply/files.rs` writes them with backups. `env.rs` resolves the paths, `agent_cli.rs` runs the agents' commands, `plugin.rs` installs the plugin from the marketplace, and `trust.rs` trusts the Codex hooks through `codex app-server`.
- `src/cli/commands/epic_assign.rs` and `src/business/store/ops/assignment/epic_assign.rs`: `agboard epic assign`. The command refuses without a terminal (`confirmation_required`) before it writes anything, previews with the store's dry run, asks for confirmation, and then calls `FileStore::assign_epic_agent`, which hands each card over with the same code as `assign_task_agent` (one save and one history entry per card) and reports every card as reassigned, already, or skipped.
- `src/cli/commands/version.rs` and `src/cli/args/version.rs`: `agboard version ls|add|release`, and the version options shared by the other commands: `PlanArgs` (`--planned-version`, `--release-version`, `--unplanned` of `add`, `edit`, and `epic plan`) and `VersionFilterArgs` (`--version`, `--release-version`, `--unplanned` of `ls` and `progress`). The store operations are in `src/business/versions/mod.rs`; `progress::build_filtered` applies the filter after readiness is decided.
- `src/business/versions/release_text.rs` (with `release_text/render.rs`) and `src/business/versions/release_doc.rs`: the release document of a version (`agboard release doc`, `POST …/release-doc`). The first is pure: it groups the tasks (planned, verified, done without acceptance conditions, remaining, moved, read from the planned-version history entries in either language), writes the block between the `agboard:generated` markers, and splices it into a file. The second holds the project lock, reads the snapshot with archived tasks, and saves the file atomically after checking it did not change. `src/cli/commands/release.rs`, `src/cli/args/release.rs`, and `src/server/api/versions.rs` are the entrances.
- `src/cli/commands/setup.rs`: `agboard setup` and `agboard update`: the options, the agent choice, and the confirmation question. `setup_remote.rs` is `agboard setup remote` and the optional remote access step of `setup`; `remote.rs` is `agboard show remote`; `src/cli/run/remote.rs` runs both when no project store is needed. `src/server/monitor_connection/settings.rs` is the shared validation and storage of the saved ngrok settings.
- `src/business/progress/nudge/`: the reminders of what agents forget. `mod.rs` has the rule registry types and the two ways to run it (`state_reminders` for the progress table, `turn_end_reminders` for the Stop hook), `rules.rs` the `RULES` list, `turn.rs` the transcript reader for Claude Code and Codex, and `cases.rs` the test cases of every rule; `src/cli/nudge_coverage.rs` is the table that maps every command and progress field to its rules. The Stop hook itself is `src/agent/stop/`. See [Nudge rules](../concepts/agents.md#nudge-rules).
- `src/skills/`: the text of the `agboard` skill (`main.md`, `topics/`) that `agboard skills` prints.
- `src/plugin_hash.rs`, `src/setup/auto_update.rs`, and `src/setup/auto_update/`: the content hash of the plugin (computed by `build.rs`), and the hook's automatic update with its lock and record. `tests/plugin_auto_update.rs` and `tests/skills_command.rs` test them.
- `tests/setup.rs` and `tests/setup_plugin.rs`: setup and update against fake agent commands (`tests/support/fake_agents.rs`). `tests/plugin_layout.rs` checks the marketplace and plugin files and their versions.
- `src/cli/commands/message/` and `src/cli/args/message.rs`: the `agboard message` commands, their JSON input (`input.rs`), and the JSON Lines events of `message ask` and `message wait` (`stream.rs`). The wait itself is `src/agent/message_wait.rs`, built on the shared wait engine.
- `web/src/features/runs/`: the run button of a card (`RunTaskButton.tsx`, drawn into the detail through `renderRunTaskButton.tsx`), the run log host and dialogs (`RunLogHost.tsx`, `RunLogDialogs.tsx`), the run API (`runApi.ts`, `epicRun.ts`), and the run log itself in `log/`. `web/src/features/tasks/lanes/` holds the lane overlay, the selection, and the lane writes that the phone screen uses.
- `web/src/features/messages/center/`: the list of messages. `model/messages.ts` holds the tabs, the counts, and `canSendAnswer`, `api.ts` reads a message and sends answers and withdrawals, `MessageBand.tsx` is the band with the counts (shared by the PC board and the phone screen), `MessageCenter.tsx` joins the band and the list, `MessageRows.tsx` draws the rows, and `MessagesSurface.tsx` is the list, the question, and the request in a modal or a bottom sheet. `web/src/features/messages/answer/` draws the question and the answer fields (`DecisionQuestion`, `DecisionAnswerFields`), and `web/src/app/model/useMessagesController.ts` wires the list to the PC board.
- `web/src/features/messages/ask/`: the **Ask AI** composer (`AskAiDialog.tsx`, `AskAiToolbar.tsx`) and `sendRequest.ts`, which builds the multipart request.
- The board (`pages/board/ui/Lane.tsx`) and the phone monitor (`pages/monitor/components/MonitorLanes.tsx`) draw the Backlog as their first lane, with the selection mode and the send to Todo from `web/src/features/backlog/`.
- `pages/board/model/useLaneOverflow.ts`: how the board's four lanes share its width. It measures the lanes area and sets `data-fit` on it (`all`, `squeeze`, or `pair`, styled in `shared/styles/app.css`), shows the edge cue and its arrow button while lanes are scrolled out of view, and brings the open card's lane into view when a card opens or the detail panel changes the width. For the screen as users see it, see [The board](../../guide/watch/board.md#narrow-windows-and-phones).
- `web/src/pages/monitor/`: the phone screen. `View.tsx` composes the header, the lane tabs, the lanes, and the bottom bar (`components/PhoneNav.tsx` and `components/PhoneNavBar.tsx`). `components/LaneTabs.tsx` is the tab bar with the counts, `components/MonitorLanes.tsx` is the lane carousel (`hooks/useLaneCarousel.ts` follows the finger, and `hooks/useLaneOverscroll.ts` reads a left swipe past the Done lane as the start of the archive selection and moves the lane with the finger, and `components/BulkArchiveTile.tsx` is the icon it uncovers), `components/SwipeableCard.tsx` with `web/src/shared/lib/gesture/useCardGesture.ts` is the hold-to-choose and slide-open gesture of a card (built on `web/src/shared/lib/gesture/useSideSwipe.ts`), `components/MonitorLaneDialogs.tsx` holds the archive confirmation of one card and opens the archive list, and `components/ArchiveListSheet.tsx` with `components/ArchiveSwipeRow.tsx` is that list (each row is the lane's `MonitorTask` card in a `.swipe-card`, and a left swipe opens Restore at once; `hooks/useArchiveSheet.ts` reads the archive while the list is open). `model/lanes.ts` holds the buttons a swipe shows. The lane order, the lanes' card order, the overlay that keeps what this phone saved on screen until the next read (`useLaneOverlay`), and the lane writes (`useLaneWrites`) belong to the cards and live in `web/src/features/tasks/lanes/`. `components/MonitorLanesScreen.tsx` composes the same parts for Storybook. `web/src/shared/viewport/stableHeight.ts` keeps the page height while the software keyboard is open.
- `scripts/release/` and `.github/workflows/release.yml`: the release archive, signing, notarization, and Formula (see [Build release](../getting-started/setup.md#build-release)).

### Project docs

- `src/business/docs/`: paths, reads, and the README templates (`templates/README.en.md`, `templates/README.ja.md`).
- `src/server/api/docs/`: the four routes on the board router.
- `src/server/push_delivery/`: Web Push delivery of board changes (`events.rs`: compare what tasks showed before and after a change, and choose one notification per task; `message.rs`: the text and link; `webpush.rs`: RFC 8291 encryption and the RFC 8292 signature; `transport.rs`: the `PushTransport` trait and its `reqwest` implementation; `ledger.rs`: `.internal/push-ledger.json`; `deliver.rs`: sending and retrying; `runtime.rs`: the task that follows the change feed; `summary.rs`, `summary/run.rs`: the periodic summary schedule and its notification). The summaries themselves are stored by `src/business/store/notify.rs` (`notify/stock.rs` keeps the newest ten and dismisses the rest after each write) and served by `src/server/api/summaries.rs`. See [Web Push delivery](../concepts/notifications.md#web-push-delivery).
- `src/business/store/project.rs`: creates `docs/` with a new project (`create_project_with_docs`) and fills it in at startup (`ensure_docs_dirs`).
- `web/src/features/docs/`: the request client (`api/docsApi.ts`), the tree, the chosen file, and following changes on disk (`model/`), and the dialog (`ui/DocsDialogContainer.tsx`, `ui/shell/` for the frame and file list, `ui/document/` for the body pane, front matter, file viewer and MDX frame).
- `web/src/shared/markdown/frontmatter.ts` and `resolveRelativeImage.ts`: the front matter split and the relative image paths the dialog uses.
- `tests/docs_*.rs`: the Rust tests of the routes, reads, README, sandbox, and ngrok entrance.

### Agents and connections

- `src/business/store/ops/assignment/`: the registry and connections (`model.rs`: records and views, `store.rs`: reading, saving, and `verify_locked`, `registry.rs`: register, rename, delete, `board_connect.rs`: the connections the board opens, `revoke.rs`: how a connection ends, `connect.rs`: reading connections, stale runs, `assign.rs`: giving a task to an agent, `roles.rs`: the one rule that picks an agent for a role, `planning_agent.rs`: the agent that plans a request). `src/business/store/ops/run_state.rs` sets a run state, through a connection when the project has agents.
- `src/business/store/session_secret.rs` reads a session's secret from the environment, and `src/agent/connection_store.rs` finds the secret a session writes with; `src/server/stale_runs.rs` sweeps quiet connections; `src/server/api/agents.rs` holds the routes; `src/cli/commands/agent.rs` is `agent ls`. `src/server/epic_run/` runs an epic in one session (`facts.rs` gathers and judges why the run goes or stops, `brief.rs` writes its first instruction, `branch.rs` reads what git and the pull request say about its branch, `collect.rs` and `progress.rs` gather how far it has come, `summary.rs` serves the run summary, and `api.rs` the routes), and `src/system/runs/epic_runs.rs` stores its key.

### Runs, recovery, and orchestrators

- `src/server/runs/`: the run operations, the one place a run of a card or an epic is started, stopped, or resumed, whatever asks for it. The board page and an orchestrator chat reach them through the same routes, and recovery, a request's implementation, a note, and a change of agent call them directly. `start.rs` (with `start/options.rs`, `start/reason.rs`, and `start/chosen_agent.rs`, which gives the card the agent a person chose once the run is registered) starts a card's run, `epic_start.rs` an epic's, `note_resume.rs` the run a note to a stopped card starts, and `stop.rs` stops the run of a card, an epic, or a request. They share `agent.rs` (the agent and provider that run the card), `blockers.rs` (the checks: the card's own runs, the provider's usage limit, the agent's session limit, and the workspace), `workspace.rs` (the card's worktree), `session.rs` (the session the run uses, since a saved one is resumed only by the agent that ran it), `enqueue.rs` (the one enqueue every start ends in, its slow part read before the lock), and one lock (`RUN_START_LOCK` in `mod.rs`). `brief.rs`, `notes.rs`, `publish.rs`, and `resume_note.rs` write the first message: the instruction, the notes still waiting, whether the session publishes its work, and why the earlier run stopped.
- `src/server/api/runtime_bridge.rs` and `run_stop.rs`: the routes of a card's run (`POST` and `GET …/tasks/{id}/run`, `POST …/run/stop`). They read the request, call a run operation, and write the answer.
- `src/server/api/usage.rs`: the two read-only usage routes (`GET …/tasks/{id}/usage` and `GET …/epics/{epic}/usage`), built by `system/runs/usage/view.rs`, which `agboard ls` and `show` use too.
- `src/server/api/notes/`: notes to a card: the inbox listing (`list.rs`), where a request goes by the card's state (`route.rs`), and a note typed into a live session (`live.rs`). The other ways a note is delivered are run operations: handed over when a stopped session resumes (`src/server/runs/note_resume.rs`) or put into the first instruction (`src/server/runs/notes.rs`); the hook is the fourth (`src/agent/hook_notes.rs`).
- `src/server/api/request_plan.rs`, `request_plan_end.rs`, `request_plan_detail.rs`, `request_run.rs` (with `request_run/`), and `request_implement.rs`: the planning run of a request, its end, its log, continuing it, and going on to implementation. `plan_answers.rs` continues a plan when its question is answered.
- `src/server/run_state_sweep.rs` and `run_state_cache.rs` derive and cache the run state of every card; `src/system/runs/state/` reads the facts and puts the state on the cards readers see (`view.rs`), and `src/domain/run_state.rs` holds the rule. `src/server/recovery/` retries a stopped run within bounds and hands it to another agent (`policy.rs` holds the bounds, `step.rs` one card's turn, `target.rs` the agents it can go to, `ask.rs` the question raised when recovery gives up, and `answers.rs` what the answer does); `src/system/recovery.rs` counts the attempts. `src/system/cleanup/` is the one way a run is ended from outside the worker, the stops the worker confirms after a restart included (`fate.rs` judges whether a card or an epic is done, archived, or deleted and how its run ends, and `finish.rs` closes the work item); `src/server/finished_runs.rs` ends the runs of finished owners, lets go of the records of epic runs that are over, and forgets the rows of deleted owners (`purge.rs` in `system/cleanup` deletes them), `worktree_sweep.rs` frees and removes worktrees, and `stale_runs.rs` puts the cards of quiet connections back to waiting.
- `src/system/execution/worker/orphan.rs` finds a provider process again after a restart, and `src/foundation/process.rs` tells a process apart from a later one that reuses its id. `src/system/resources/` allocates and releases what a run holds: `slot.rs`, `reservation.rs`, `connection.rs`, and `worktree.rs` (see [What a run holds](../concepts/agents.md#run-resources)).
- `src/system/execution/acp/` is the ACP client of every launch (`own.rs` for our own agents, `external.rs` for a provider in `providers.json`, `parity/` the replay suite over `tests/fixtures/acp`), and `src/system/providers/acp_agent/` is our own agents, started with the internal arguments `acp codex` and `acp claude`.
- `src/system/run_log/` turns a provider's output into the provider-neutral log (`acp.rs`, `claude.rs`, `codex.rs`, with `notes.rs` for the notes a person typed), `src/system/runs/card_runs.rs` and `src/system/run_log/source.rs` list a run's output files, and `src/server/api/run_log.rs` (with `run_log/`) streams it, a card's whole history, a request's, or an epic's, also for a completed card.
- `src/business/store/ops/assignment/orchestrator.rs`, `orchestrator_approve.rs`, and `orchestrator_end.rs`, `src/server/api/orchestrators.rs` and `orchestrator_scope.rs`, `src/agent/orchestrator_identity/`, and `src/cli/commands/orchestrate/`: the orchestrator connection, from the request a chat files to the default-deny table of what an approved chat may do.
- `src/server/notice_actions.rs` and `src/business/decisions/record/kind.rs`: notices, the questions that need no answer, and what answering one does.
- `web/src/features/messages/ask/`, `web/src/features/runs/log/`, `web/src/features/agents/`, and `web/src/features/orchestrators/`: the web side of the same flows. The Ask AI screen (the target picker, the notes, stopping a run, and the planning agent choice), the run log dialog (`RunLogDialog.tsx`, `EpicRunLog.tsx`, `RunStartBar.tsx` for resuming with another agent, and `ChatComposer.tsx` for a note), the agent settings (roles, tool, and session limit of each agent), and the approval requests and active chats of orchestrators. The screens themselves are described in the [user guide](../../guide/delegate/agents.md).

### First-run guide

- `src/business/store/onboarding_state.rs`: the state file, which records only whether the guide was seen.
- `src/server/api/onboarding.rs`: the guide's two routes.
- `src/server/api/send.rs` and `src/server/api/draft_wire.rs`: the two send routes (a task and an epic), and the reading of the `draft` field of a request (`"human"` or `null`).
- `web/src/app/onboarding/`: the request client, the controller, the sample cards and question, the sample answer form, and the layer.
- `web/src/app/development/mock-server/guide.ts`: the demo's two guide routes.
- `web/src/features/onboarding/ui/`: the view parts.
- `e2e/tests/app/onboarding.spec.ts`: the end-to-end tests.
- `web/src/app/dialogs/TaskPreviewDialog.tsx`: the task preview's server wiring: entering and leaving the draft, reading the card again, and the running and archived states.
- `web/src/app/model/useStreamSubscriptions.ts`: the change subscriptions that the previews and the Docs dialog follow.
- `e2e/tests/card/preview.spec.ts` and `e2e/tests/epic/preview.spec.ts`: the task preview's and the epic preview's end-to-end tests.

### Browser demo

- `web/src/app/development/mock-server/`: the sample-data server without Node APIs, shared by the sample-data mode, the demo, the unit tests, and Storybook. `sampleJa.ts` holds the Japanese text of the sample boards.
- `web/src/app/development/mocks/`: the MSW handlers over the sample-data server (`handlers.ts`, `request.ts`), shared by the demo, the sample-data mode, the unit tests, and Storybook (see [Mock handlers](../getting-started/setup.md#mock-handlers)). `start.ts` starts the demo or sample-data mode in the page, `browser.ts` starts its Service Worker, and `locale.ts` decides the starting language.
- `web/mock-browser.ts`: the Vite plugin of the `demo` and `mock` modes. It provides the sample data as a virtual module, serves or emits the worker script, and fills the page's placeholders.
- `web/demo-build.ts`: the `demo` mode's base path and output folder.
- `e2e/playwright.docs.config.ts` and `e2e/docs/`: the documentation site suite, run against the built site. See [Documentation and images](../docs-and-images.md#documentation-site).
- `e2e/playwright.demo.config.ts` and `e2e/demo/`: the demo suite, run against the built documentation site. See [The browser demo](../concepts/demo.md).

### Fake agent CLIs for E2E

- `e2e/helpers/agents/`: the fake `claude`, `codex`, and external ACP provider. `install.mjs` (typed by `install.d.mts`) writes the commands into a folder and returns the handle that specs and capture scripts use; `fake-claude.mjs`, `fake-codex.mjs`, and `fake-provider.mjs` are the three protocol adapters; `engine.mjs` reads a script and plays its steps through an adapter; `plugin.mjs` answers the plugin commands of `agboard setup`; `chat.mjs` plays a script as a person's own chat; `util.mjs` has the shared waiting, running, and logging pieces.
- `e2e/fixtures/runs/`: the scripts the fakes play, one JSON file each. See [The fake agent CLIs](../concepts/fake-agents.md).
- `e2e/helpers/fixtures.ts`: puts the fakes first on the `PATH` of each worker's main serve and gives every test the `fakeAgents` fixture. `e2e/helpers/clock.mjs` holds `fixedInstant` and `pinClock`, which the specs and the capture scripts share. `e2e/scripts/lib/sample-board.mjs` builds the sample board for the capture scripts (`startServer` and `fakeAgents()` put the fakes on the server's PATH), and `e2e/scripts/lib/capture-step.mjs` names the capture and the element in a failure.
- `e2e/helpers/agent-run.ts`: a board whose agent is the fake `claude`, for the specs that start runs. Each worker gets one serve with two projects (`Run log`, and `Run queue` whose agent runs one session at a time) and the helpers that open a card and start its run (`runNow`).
- `e2e/tests/messages/`: the screen specs of questions and notices (answering, attachments, the list and its counts, summaries, urgent questions, the phone swipe). `e2e/tests/request/`: the Ask AI input, its attachments, and its target card. `e2e/tests/run-log/`: the run log chat, the course of a run (subagents, stop and resume, queue), and the modal and drawer switching rule, all on the fakes.
- `e2e/tests/board/`, `e2e/tests/card/`, and `e2e/tests/epic/`: the screen specs of the board (lanes, reorder and move, Backlog, bulk archive, live updates, projects, header menu, docs, planned versions), of a card's details and editing (acceptance conditions, drafts and previews, Markdown, attachments, history, the panel width), and of the epics (list, details and waves, editing, move). `e2e/helpers/board-ui.ts` has their lane, card, notice, and drag helpers, and `e2e/helpers/own-serve.ts` gives a spec a data area and a serve of its own for each test, which it can restart.
- `e2e/tests/settings/`, `e2e/tests/archive/`, and `e2e/tests/app/`: the screen specs of Settings (the theme and its storage failures, dialog focus, notifications, the sleep schedule, the language and theme shared across screens, agents), of the archive (archiving, restoring and deleting, history, paging at the PC and phone widths), and of the whole app (the language, the first-run guide, `agboard setup`, a page that outlives a restart of its serve, and the request guard of the server (`protection.spec.ts`: the token and the Origin a write needs)). `e2e/helpers/settings-ui.ts` has the settings and theme dialog helpers; `e2e/tests/card/history-files.spec.ts` checks the task files this version refuses, and `e2e/tests/messages/answer-record.spec.ts` the answer given in the phone sheet.
- `e2e/tests/phone/`, `e2e/tests/remote/`: the screen specs of the phone screen (lanes and swipes, a held card's tiles, the Backlog selection, the Done lane's archive, the archive drawer, the bottom bar and its sheets, the safe area, the software keyboard on a phone and a tablet, the layout switch at 768px, the task drawer's update hold, result links, the orchestrator approval, and the planned version) and of the remote entrance (the passcode, project switching, answering, deep links, ngrok's warning page, the PC connection dialog, and live updates). The phone specs use `e2e/helpers/phone.ts` (a data area and a serve of their own for each test with one project, and the finger helpers) and `e2e/helpers/keyboard.ts` (the stand-in for the iOS keyboard); the remote specs use `e2e/helpers/remote.ts`, which starts the phone entrance of `e2e/helpers/phone-entrance.mjs` over a data area holding the sample board. `e2e/tests/smoke/phone-entrance.spec.ts` is the one spec that runs in WebKit (the `webkit-iphone` project) and not in Chromium.
- `e2e/tests/smoke/`: the smoke specs, one ordered flow each on the fakes; `completion.spec.ts` is the request-to-done flow, `epic-session.spec.ts` is one session running an epic to completion, and `recovery.spec.ts` is a stopped run resumed by a person or by the board.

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
| Web server | axum<br>tokio | SSE and JSON APIs with little code. tokio also runs the question wait. |
| File watching | notify 8.2 | FSEvents on macOS and ReadDirectoryChangesW on Windows. Events are coalesced on tokio without a separate debouncer. |
| Frontmatter | serde_yaml_ng 0.10 | `serde_yaml` is deprecated and `serde_yml` unmaintained. Unknown keys are kept as `Value`. |
| JSON, time, hashing | serde / serde_json<br>chrono<br>sha2 | Shared types for output and the API; UTC storage; content versions. |
| Other Rust crates | dirs<br>thiserror<br>getrandom<br>reqwest + eventsource-stream<br>toml_edit<br>ngrok<br>keyring | Home directory, typed errors, random IDs and tokens, SSE for the question wait, comment-preserving TOML edits in `setup`, the in-process ngrok tunnel for remote access, and the OS credential store for a saved ngrok token. |
| UI | TypeScript<br>Vite<br>React | Typed UI state and API shapes. The build is embedded in the binary. |
| UI libraries | nuqs<br>shadcn/ui (Radix)<br>Tailwind CSS<br>lucide-react<br>i18next<br>@dnd-kit/react | URL state, accessible primitives, styling, icons, English and Japanese strings, drag and drop. |
| Markdown | react-markdown + remark-gfm<br>Milkdown Crepe 7.22<br>mermaid 12 | Rendering without raw HTML, WYSIWYG editing that round-trips to Markdown, strict-mode diagrams. |
| Tests | assert_cmd, predicates, tempfile<br>expectrl<br>Vitest, Testing Library<br>Playwright | CLI against temporary data areas, prompts in a pseudo-terminal, UI units and components, browser end to end. |
| Documentation | VitePress 1.6<br>mermaid 11 | A separate dependency tree in `docs/package.json`. |

</div>

Do not bulk-upgrade dependencies as part of an unrelated change. New dependencies resolve to compatible stable versions, pinned in `Cargo.lock` and `web/pnpm-lock.yaml`.
