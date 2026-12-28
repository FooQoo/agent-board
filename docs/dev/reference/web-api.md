# Web API

The HTTP API of `agboard serve`. How a request is handled, including the write guard, is described in [Server and web UI](../concepts/server-and-ui.md).

Task writes accept optional `X-Agboard-Language: en` or `ja` for generated history. The board sends its current UI language. The language saved in the settings (`GET`/`PUT /api/preferences`) wins over the header; the header applies only while no valid setting is saved. Missing, repeated, or unsupported values then fall back to the task body’s language. This affects only generated text for that request; explicit reasons and stored history stay unchanged. See [History](../concepts/history-and-decisions.md#history).

## Through the remote entrance

The remote (Tailscale) entrance serves the board page and the routes below under the same paths, behind a passcode session instead of the local Host, Origin, and token checks. The page there holds no token. A change sends the session's CSRF token in `X-Agboard-Csrf`, and the session is opened with `/api/remote/session` and `/api/remote/unlock`. See [Entrance routes](./remote-routes.md#the-board-app-through-the-entrance) for those two routes and for what the entrance does not serve (the connection settings, `POST /api/notify`, `POST /api/lamp/events`, and `docs/open`).

## Endpoints

| API | Contract |
| --- | --- |
| `GET /` | HTML with the write token in `meta[name=agboard-token]`. |
| `GET /api/projects` | `projects` (id, name, createdAt) and `catalogVersion`, without tasks. 200 even when empty. |
| `POST /api/projects/{projectId}/tasks` | Creates a Todo/Idle task from title, body, acceptance, `resultPlans`, assignee, and optionally `draft: "human"` (`"ai"` is 422 `invalid_value`), `epicId`, and `plannedVersion`. The server composes and validates the frontmatter and saves the task with its epic and version in one save, through the same function as `agboard add`; an unknown epic is 404 `epic_not_found`, an unlisted version is refused, and nothing is created. 201. |
| `POST /api/projects/{projectId}/tasks/multipart` | Creates a regular task with images, or an AI task from a short request with its optional epic and images, in one multipart submission. See below. |
| `PATCH /api/projects/{projectId}/tasks/{id}` | Updates title, body, acceptance, `resultPlans`, and optional `finalize: true` on a **draft** task. `draft` takes `"human"` or `null`; any other value, `"ai"` of earlier versions included, is refused (also in the multipart form). Body alone keeps the frontmatter; acceptance alone keeps the body; `description` with `body` is 422 `invalid_value`. Last write wins. Non-draft is 409 `task_not_draft`. The same write with images is `PATCH …/tasks/{id}/multipart`, which `PATCH …/tasks/{id}/attachments` also answers. |
| `PUT /api/projects/{projectId}/tasks/{id}/draft` | Sets `draft` (required): `"human"` makes the task a person's draft and `null` finalizes it. Any other value, `"ai"` included, is refused and nothing is written. With `discard: true` (only together with `null`) the draft is taken back without finalizing, and the history records `Discarded draft changes.`. A running task is 409 `invalid_state_for_draft`. |
| `POST /api/projects/{projectId}/tasks/send` | `{"taskIds": [int]}`. Acts as a person: sends the Backlog cards in `taskIds` to Todo in one save, each together with the other Backlog cards of its epic (a card without an epic goes alone; a draft epic, a card a person is editing, an archived card, and cards in Doing or Done are not pulled along), and answers `{sent, epics, changed}`. `sent` lists every card that moved, the asked ones and the ones that came along, in Backlog order; `epics` lists `{epicId, count}` for each epic, most cards first. History records one entry on each card that came along: `It moved to Todo as part of the epic's series.` An empty `taskIds` is 422 `invalid_value`; a card a person is editing among the asked ones is 409 `task_is_draft` and nothing moves. The send of one card, from the next route or `agboard mv`, never pulls siblings along. |
| `POST /api/projects/{projectId}/tasks/{id}/send` | Acts as a person: sends only this Backlog task to Todo, at the end of Todo (the other Backlog cards of its epic stay), and answers `{task, sent, changed}`, where `sent` is `[id]` when the task moved and `[]` otherwise. A task already out of the Backlog is `changed: false` and nothing is written, so a retry is safe. A person's draft is 409 `task_is_draft`, an archived task 409 `task_archived`. History records `A person sent the task to Todo.` The CLI has no send command: `agboard mv <id> todo --actor human` applies these same rules through the same function (`FileStore::send_task_locked`). |
| `POST /api/projects/{projectId}/epics/{epicId}/send` | `{"taskIds"?: [int], "reason"?: string}`. Acts as a person: sends the epic's Backlog tasks (or only `taskIds`) in one all-or-nothing save and answers `{epic, sent, changed}`, where `sent` lists the task IDs moved. A `reason` that is not blank is added to each card's history entry and is checked by `FileStore::send_epic`, the same function as `agboard epic send --reason`: over 10,000 characters is 422 `invalid_value`. A `taskId` that is not an open card of the epic is 422 `invalid_value`. A person's draft epic is 409 `epic_is_draft` and a draft task 409 `task_is_draft`. |
| `PUT /api/projects/{projectId}/tasks/{id}/acceptance/{condition}` | `{"done": true\|false}` sets one condition as a person, with no version: the latest `TASK.md` is changed under the lock and the choice wins. Answers `{task, changed}`. An archived task is 409 `task_archived`; an unknown condition is 422 `invalid_argument`. |
| `POST /api/projects/{projectId}/tasks/{id}/external-edit/confirm` | `{"expectedDocumentVersion": "<version>"}` confirms the direct edit shown by the board. If the current document version differs, returns 409 `task_document_changed` and leaves it awaiting review. Answers `{task}`. |
| `GET`/`POST /api/projects/{projectId}/versions` | Read the project's versions, or list one by creating `docs/release/<name>.md` from the release-note template and issuing one Backlog card for writing its notes. `GET` answers `{versions, releaseVersion}` from the index; `POST {"name"}` answers the same with `changed`. See [Planned versions](#planned-versions). |
| `PUT /api/projects/{projectId}/versions/release` | `{"version": string \| null}` sets or clears the release version, listing a version that is not listed yet by creating its file. Answers `{versions, releaseVersion, changed}`. |
| `POST /api/projects/{projectId}/release-doc` | `{"version": string \| null}` generates the release document of that version, or of the release version for `null`, as `release doc` does. Answers `version`, `path` (`docs/release/VERSION.md`), `created`, `changed`, the counts `planned`, `verified`, `doneWithoutAcceptance` (planned Done cards with no acceptance conditions), `remaining`, `moved`, and `published` (the planned cards with a linked publication record, see [Version reports](../../guide/delegate/release-reports)). No release version is 422 `no_release_version`; damaged markers, or a file that changed while it was generated, are 409 `release_doc_refused`. Open the path through the Docs routes. |
| `PUT /api/projects/{projectId}/tasks/{id}/planned-version` | Sets one task's planned version as a person: `{"choice": "named" \| "release" \| "unset", "version"?, "expectedPlannedVersion"?}`. Answers `{task, changed}`. It also works on a Done or archived task. A stale `expectedPlannedVersion` is 409 `planned_version_changed`. See [Planned versions](#planned-versions). |
| `POST /api/projects/{projectId}/epics/{epicId}/planned-version` | Sets the planned version of the tasks of an epic that the person left checked, or previews it with `dryRun`. Answers `{changed, unchanged, skipped, skippedReasons, dryRun}`. See [Planned versions](#planned-versions). |
| `PUT /api/projects/{projectId}/tasks/{id}/epic` | `{epicId: string \| null}`. Unknown EPIC-ID is 404 `epic_not_found`. |
| `POST /api/projects/{projectId}/tasks/{id}/move` | `taskStatus`, optional `reason`, and optional `fromStatus`, the status the page showed when the user chose the move. With `fromStatus`, a task that is no longer in that status is 409 `task_status_changed` and nothing is written; the body adds `currentStatus`, the status the task has now, so the page can show it and the user can move again from there. A person's move of a Backlog task to Todo is a send (the rest of its epic is not pulled along by this route; the board sends through the send routes); to Doing or Done it moves the card like any other and follows the rules of a send: a card in editing is 422 `task_is_draft`. Moves by an agent are never made through this route; the CLI refuses them with `human_only` (to Todo) or `task_in_backlog` (to Doing or Done). The board and the phone screen send no `reason`, so the server generates one, and always send `fromStatus`; a refused move leaves the card where it is and the screen shows a short notice. |
| `POST /api/projects/{projectId}/tasks/{id}/agent-status` | Changes the run state within the state rules: in Doing only Idle to Running, Running to Paused, and Paused to Running. Any other change is 422 `invalid_state_change`, and a value other than `idle`, `running`, or `paused` is 422 `invalid_value`. The web endpoint always acts as the person and ignores any supplied `actor`; the agent refusals (Paused and Doing to Todo are `human_only`, 403) apply to the CLI with `--actor ai`. The UI has no entry point for it. `agboard state` makes the same change through the same function. When the board's database cannot be read, the route answers `database_error` (500) or `database_busy` (503) and changes nothing. |
| `POST /api/projects/{projectId}/tasks/{id}/reorder` | `{"beforeId": int \| null}` puts the task before another task of the same lane, or at the end of the lane for `null`. Answers `{task, changed}`. |
| `DELETE /api/projects/{projectId}/tasks/{id}` | Deletes archived tasks only; others are 409 `task_not_archived`. 204, or 404 when already gone. |
| `GET …/tasks/{id}/results` | The task's results, oldest first, with the task's plans: `{taskId, results, resultPlans}`; each plan carries `deliveredResultVersion` (`null` until a result delivers it); each result has the fields in [Results](./files.md#results), including `title`. An unknown task is 404 `task_not_found`. Results are also in the `results` array of every task object the API returns. The Summary and Detail streams do not carry them. |
| `POST …/tasks/{id}/results` | Records a publication of the task in a version, or a delivery of a result plan; it adds no image (use `result add --file` for images). The JSON body is `{summary, title?, key?, link?, final?, plan?, published?}`; other fields are 422/400. With `published` (a version name, validated like `version add`) it records a publication: `link` is required, `final` and `plan` are refused, the summary gains a first line `Published: <published>`, and the result is a progress result. With `plan` (`RP-<n>`, a plan of this task) it delivers that plan as `result add --plan` does: `summary` may be left out and then reads as the plan's content, the title defaults to the plan's content, a final plan makes the result final, and `final: true` with an intermediate plan is 422 `invalid_value`. An unknown plan is 404 `result_plan_not_found`; a plan a saved result already delivers is 409 `result_plan_delivered`. Task objects carry `deliveredResultVersion` on each of `resultPlans`. A Done task takes a publication, and takes a final result only when it has none yet; any other result is refused with `task_is_done`, except that a retry of a recorded result succeeds. An archived task (`task_archived`) or a draft (`task_is_draft`) does not. Returns 201 `{task, result, created}`, or 200 with `created: false` when the same record (same `key`, by default the same content) already exists. |
| `…/tasks/{id}/attachments`, `…/attachments/{attachmentId}` | Task images (GET, POST, DELETE), matched by ProjectId, task ID, and attachment ID. |
| `GET`/`POST /api/projects/{projectId}/epics` | List and create epics (id, name, color, draft, document or body). No `acceptance` input. 201. |
| `GET`/`PATCH`/`DELETE /api/projects/{projectId}/epics/{epicId}` | Read, or update name, color, draft, document or body, and the task order (`waves`, a list of task ID lists). Keeps the body and unknown metadata. The update does not refuse a draft epic; the CLI does (`epic_is_draft`). `draft: null` releases a person's draft, and nothing is recorded because an epic has no history. Saves the epic's record and `EPIC.md` in one atomic save. `DELETE` answers 204; it is refused with 409 `epic_open_ended` for `BUG` and `ENHANCEMENT`, and with 409 `epic_in_use` while any task, archived ones included, names the epic. |
| `…/epics/{epicId}/attachments`, `…/{attachmentId}` | Epic images. |
| `POST …/tasks/{id}/archive`, `POST …/tasks/{id}/restore` | No body. Repeating either on a task already in that state returns the same task unchanged. |
| `POST …/tasks/archive-done` | `{ids: number[]}`; empty, duplicate, or invalid IDs are 422. Returns `{tasks, archivedCount}`. |
| `GET /api/projects/{projectId}/archive` | One page of the archived tasks. See [Archive pages](#archive-pages). |
| `GET /api/projects/{projectId}/summary` | The list data for the board: project, `version`, tasks, epics, and problems, without any body text. See [Summary and Detail](#summary-and-detail). |
| `GET /api/projects/{projectId}/tasks/{id}/detail` | One task's body, acceptance conditions, and history as an NDJSON stream. Archived tasks are read the same way. |
| `GET /api/projects/{projectId}/epics/{epicId}/detail` | One epic's document as an NDJSON stream. |
| `GET /api/projects/{projectId}/docs/tree`<br>`GET /api/projects/{projectId}/docs/file`<br>`GET /api/projects/{projectId}/docs/assets`<br>`POST /api/projects/{projectId}/docs/open` | The project's documents in `docs/`, read-only: the folder tree, one Markdown or MDX file, an image, and opening the folder or a file in the computer's own app. See [Project docs](#project-docs). |
| `GET /assets/{name}` | Only the content-named scripts and stylesheets listed in the table generated by `build.rs`; others are 404. Immutable caching, gzip when `Accept-Encoding` allows it, `Vary: Accept-Encoding`. |
| `GET /docs-sandbox`<br>`GET /docs-sandbox/{name}` | The page that runs a document's MDX, and its content-named script (any other name is 404). A fixed page with no token and no board data. It has its own `Content-Security-Policy`: `default-src 'none'; script-src 'self' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'`, and `X-Content-Type-Options: nosniff`. The board embeds it in an iframe with `sandbox="allow-scripts"`. See [MDX in the Docs](../concepts/security.md#mdx-in-the-docs). |
| `GET /api/events` | SSE: `ready` after subscribing with the board's build ID (`{"build":"<16 hex>"}`), `changed` with the changed resources (see [Change events](#change-events)), `preferences` after a saved language or theme change (the same JSON as `GET /api/preferences`), `docs` after a change to a project's docs on disk (see [Project docs](#project-docs)), a keep-alive comment every 15 seconds. |
| `GET /api/preferences` | The saved language and color theme: `locale`, `theme` (`mode`, `accent`), and `revision`. A missing or unreadable file gives the defaults. Never cached. See [Display preferences](#display-preferences). |
| `PUT /api/preferences` | Saves the `locale`, `theme`, or both, from the JSON body, and returns the same shape as `GET` with `revision` raised by one. Unknown fields and invalid values are 422 `invalid_preferences`; a failed write is 500 `preferences_unavailable`. A refused or failed save leaves the saved value unchanged. |
| `GET /api/projects/{projectId}/summaries`<br>`POST /api/projects/{projectId}/summaries/{summaryId}/dismiss` | The project's periodic summaries, newest first, and dismissing one. See [Periodic summaries](#periodic-summaries). |
| `GET /api/notification-settings` | Which notifications the phone receives: `kinds`, `summary`, and `revision`. A missing or unreadable row gives the defaults. Never cached. See [Phone notification settings](#phone-notification-settings). |
| `PUT /api/notification-settings` | Saves the `kinds` group, the `summary` group, or both from the JSON body, and returns the same shape as `GET` with `revision` raised by one. Invalid bodies are 422 `invalid_notification_settings`; a failed write is 500 `notification_settings_unavailable`. |
| `POST /api/notify` | Asks every client to re-fetch. Changes no data and needs no token. 204. |
| `POST /api/lamp/events`<br>`GET /api/lamp/sessions`<br>`GET /api/lamp/stream` | The Lamp board of the agents' chats: the events from `agboard lamp hook` (local only), the whole board, and its server-sent events. See [Lamp](#lamp). |
| `GET /api/health` | `ok` and `pid`. |
| `GET /api/monitor-connections` and the routes under it | The remote (Tailscale) connection. See [Remote connection](#remote-connection). |

### Planned versions {#planned-versions}

The board changes a project's versions and the version each task is planned for through the routes below. Only a person uses them, so the actor is always the person. They take the same write guard as every other write, and the entrance routes serve them behind the passcode session. For what is stored, see [Planned versions](./files.md#planned-versions).

- **Versions.** `GET …/versions` and the `POST`/`PUT` that change them answer `versions` (the stems of the `*.md` files directly in the project's `docs/release/`, in natural order, newest first) and `releaseVersion` (`null` when none is set, or when its file is missing). A name is 1 to 64 characters with no whitespace, control, or file-name characters (`/ \ : * ? " < > |`) and no leading dot, and may be non-ASCII; anything else is 422 `invalid_value`. A project lists at most 200 versions. `POST …/versions` with a listed name, and `PUT …/versions/release` with the value already set, change nothing and answer `changed: false`; an existing version file is never overwritten. A new version's file is a copy of `docs/release/TEMPLATE.md`, and the call also creates one Backlog card for the AI to write the release notes, once per version (see [Planned versions](./files.md#planned-versions)). Adding a version never changes `releaseVersion`.
- **One task.** `choice` is `named` (with `version`, which the project must list), `release` (the project's release version, stored as its name), or `unset`. A `version` with another choice, a missing `version`, an unlisted version, and `current` without a release version are 422. An archived task is 409 `task_archived`; a draft or Done task can be changed by a person. The same value again is `changed: false` and writes no history.
- **Conflicts.** `expectedPlannedVersion` is the planned version the page showed, `null` for none. When the task has another one now, nothing is written and the answer is 409 `planned_version_changed` with `currentPlannedVersion` beside `error`, so the page can show it and read again. Leave the field out to save the choice over the latest file.
- **One epic.** `{"choice", "version"?, "scope": "unplanned-only" \| "all", "taskIds": [int], "dryRun"?: bool}`. Only the listed tasks are looked at, and each must belong to the epic (otherwise 422 `invalid_value` and nothing is written), so the page sends the rows the person left checked. Archived and Done tasks are skipped for every actor, because a shipped version is not rewritten; with `unplanned-only`, a task that already has a version is skipped too. `changed`, `unchanged`, and `skipped` list task IDs, and `skippedReasons` maps each skipped ID to `archived`, `done`, or `planned`. Each task is saved on its own, so a failure part way leaves the earlier tasks changed and a retry finishes the rest.
- **Preview.** With `dryRun: true` the server runs the same rules and writes nothing, so `changed` is what the real request would change. The page asks the server instead of working it out from the Summary, so the preview cannot disagree with the write, and a card changed by another client since the last refresh is counted correctly.

### Summary and Detail

The board reads a project in two steps. The Summary lists everything a card or a list row shows. The Detail streams what is read only when a card or an epic opens. The same routes are served through the remote entrance behind the passcode session; see [Entrance routes](./remote-routes.md). A project ID in the path selects what is read. It is not an access right.

The shapes below are fixed by the Rust types in `src/server/contracts/` and by the golden examples in `tests/fixtures/data-layer/`, which the Rust and TypeScript tests both read.

**Summary.** `GET …/summary` returns `project` (`id`, `name`, `versions`, `releaseVersion`), `version`, `tasks`, `epics`, and `problems`. The response never holds a body, acceptance text, history, epic document, or image bytes. It is built from the projection in the index, so no file is read for it. Archived tasks are not listed (the epics count them). `version` is a hash of the parsed data and is also the `ETag` (`"<version>"`); a request whose `If-None-Match` names it (a list, a weak tag, or `*` also match) gets `304` with no body. A missing project is 404 `project_not_found`, a malformed ID is 422 `invalid_value`, and a project whose row in the database cannot be read gets that error.

| Item | Fields |
| --- | --- |
| Task | `id` (integer), `title`, `taskStatus`, `agentStatus` (the run state the agent reported), `assignee`, `draft`, `position`, `epicId` (or `null`), `acceptance` (`done`, `total`), `acceptanceError`, `plannedVersion` (or `null`), `createdAt`, `updatedAt`, `taskStatusChangedAt`, `agentStatusChangedAt`, `waitingFor` (only for a Todo card of an ordered epic that cannot start yet: the first unfinished card of the waves before its own, as `order_blockers` in `src/server/epic_order.rs` judges it), `canReturnToBacklog` (a person may take the card back to the Backlog: a Todo card that is Idle and has no results, by the same rule the move applies), `onboardingSample` (only on cards written by earlier releases' guide), and `detailVersions` (`document`, `history`). The names match the board's `Task`. |
| Epic | `id` (string), `name`, `color`, `draft`, `waves` (the task IDs as a list of waves, for example `[[566],[572],[569,570,571]]`; empty when the epic sets none), `wavesError` (the stored order cannot be read, so `waves` is ignored), `progress` (`todo`, `doing`, `done`, `archived`, `total`, and `backlog` when it is not 0), and `detailVersions` (`document`). |
| Problem | `file`, `field`, `reason`, as in the board. |

Every version is an opaque string: a content hash of the parsed data. It does not depend on the server run, so a cached value can be compared after a restart. Compare versions for equality only.

**Detail.** `GET …/tasks/{id}/detail` and `GET …/epics/{epicId}/detail` answer `200` with `Content-Type: application/x-ndjson` and `Cache-Control: no-store`. Each line is one JSON object whose `type` names the event:

| `type` | Fields | Meaning |
| --- | --- | --- |
| `start` | `resource` (`task` or `epic`), `id`, `projectId`, `sections`, `versions` | The first line. `versions` names exactly the requested sections. |
| `section-start` | `section` (`document` or `history`) | Opens a section. |
| `attachments` | `items` | The resource's attachments. Sent once in the `document` section, right after `section-start` and before the first block. Not counted in `section-end`'s `count`. |
| `block` | `kind` (`markdown` or `mermaid`), `text`, optional `images` | A top-level Markdown block of the document. Joining the blocks gives the body. Each image has `src` (the URL used in `text`) and, when the file header can be read, `width` and `height`. |
| `acceptance` | `id`, `text`, `done` | One acceptance condition, in full. Tasks only; it follows the blocks. |
| `history-item` | `at`, `reason` | One history entry, oldest first. Tasks only. |
| `section-end` | `section`, `count` | Closes the section. `count` is the number of item lines in it. |
| `complete` | `versions` | The last line. It repeats the `versions` of `start`, both computed from one snapshot. |

The order is `start`, then for each requested section `section-start`, its items, and `section-end`, then `complete`. The `document` section comes before `history`. A task's `document` section holds blocks followed by acceptance conditions; an epic has only a `document` section. A stream that ends without `complete` is incomplete: the client discards what it received.

`?sections=document`, `?sections=history`, or `?sections=document,history` choose the sections; without the parameter both are sent, and an epic has no `history`. Any other value is 400 `invalid_sections`. A missing project, task, or epic is 404 before the stream starts. A failure after the first line sends no `complete` and closes the connection.

#### Change events

`changed` carries the changed resources:

```json
{"instanceId": "inst-5f3a", "seq": 42, "projectId": "…", "changes": [
  {"resource": "task", "id": 302, "facets": ["summary", "history"]},
  {"resource": "epic", "id": "EPIC-1", "facets": ["document"]},
  {"resource": "project", "id": "…", "facets": ["deleted"]}
]}
```

| Field | Meaning |
| --- | --- |
| `instanceId` | One value per server start. A new value tells a client that `seq` began again. |
| `seq` | An integer that grows by one per `changed` within an instance. A gap means an event was missed. |
| `projectId` | The project the changes belong to. The stream carries every project and the page ignores the others. |
| `changes[].resource` | `task`, `epic`, `project` (the project list changed: created, renamed, deleted), or `messages` (the project's [periodic summaries](#periodic-summaries) changed; the ID is the project's). |
| `changes[].id` | An integer for a task, a string for an epic and for a project. |
| `changes[].facets` | A non-empty list without repeats. `summary`: title, status, position, epic, acceptance counts. `document`: the body and acceptance text. `history`: the history. `deleted`: the resource is gone. A project and `messages` have only `summary` or `deleted`. Moving a task to the archive, or restoring it, is a `summary` change. |

A client that sees a gap in `seq`, a new `instanceId`, or an event it does not know drops the Summary and the related cached details. `ready` and `preferences` are unchanged.

The server compares the parsed data before and after every reload, so a save that changes nothing the Summary or a Detail shows sends no event. A file that cannot be parsed changes every facet of its resource. A stream that fell too far behind gets `resync` (`{"instanceId", "seq"}`, the newest number) instead of the events it missed, and the client fetches everything again.

### Remote connection

These routes exist only on the local listener (`127.0.0.1`); the remote entrance never serves them. A read must come from the local page: a foreign Host, cross-site `Sec-Fetch-Site`, or foreign Origin is 403. The writes pass the same browser write guard as other writes.

| API | Contract |
| --- | --- |
| `GET /api/monitor-connections` | The current state, described below. Its only secret is the passcode. |
| `PUT /api/monitor-connections/settings` | Saves `{enabled, revision, provider?}` and returns the state. `provider` may be left out; when sent it must be `tailscale`. `revision` must be the one last read. Unknown fields are 422 `invalid_value`; a stale revision is 409 `revision_conflict`; a failed save is 500 `save_failed` and changes nothing. Saving while the connection runs does not replace it; only a start does. |
| `POST /api/monitor-connections/start` | Starts the connection through Tailscale Serve and answers 202 with the state (usually `starting`). No body. A disabled setting is saved as enabled first. A start while the connection runs replaces it and makes a new passcode. Unreadable saved settings are 409 `settings_unreadable`; a failed save is 500 `save_failed`. |
| `POST /api/monitor-connections/stop` | Stops the connection, saves it as disabled, and answers 200 with the state. |
| `GET /api/monitor-connections/devices` | The registered devices, the one seen last first: `{"devices":[{"id","label","createdAt","lastSeenAt"}]}`. Never holds a token or its digest. Works while the connection is paused. |
| `DELETE /api/monitor-connections/devices/{id}` | Unregisters a device and answers 200 with the devices that are left. Its live sessions and open event streams end at once. An unknown id is 404 `device_not_found`; if the list cannot be saved nothing changes and the answer is 500 `save_failed`. |

The state object has these fields:

| Field | Meaning |
| --- | --- |
| `status` | `disabled`, `needs_config`, `starting`, `ready`, `reconnecting`, `failed`, or `stopping`. |
| `url` | The public HTTPS address (the machine's `ts.net` name) once `ready`; otherwise `null`. |
| `revision` | The settings revision, for `PUT`. |
| `settings` | `enabled` and `provider` (always `tailscale`). |
| `activeProvider` | `tailscale` while a connection is `starting`, `ready`, or `reconnecting`; otherwise `null`. |
| `failure` | `null`, or one of `public_url_invalid`, `internal`, `config_unreadable`, `config_invalid`, `tailscale_not_installed`, `tailscale_not_logged_in`, `tailscale_https_disabled`, `tailscale_serve_failed`, `tailscale_serve_busy`. |
| `passcode` | The 4-digit passcode of the running connection, for the PC to show. Present only while `status` is `ready`; omitted when the connection is starting, stopped, or failed. It is the one secret this API returns. |

A start reports its progress through this state; poll `GET` until `status` leaves `starting`. The count of wrong guesses and the sessions never appear in any response or in the settings, and the passcode appears only here (and on the `serve` startup line). The settings are stored as described in [Shared files](./files.md#monitor-connection-settings). The error codes are in [Error codes](./errors.md#remote-connection).

### Display preferences

`GET` and `PUT /api/preferences` are on the local listener, and the remote entrance serves the same pair behind the session (see [Entrance routes](./remote-routes.md)). The file behind them is described in [Shared files](./files.md#display-preferences).

`PUT` takes a JSON body with `locale` (`en` or `ja`), `theme` (`{"mode": "light" | "dark", "accent": <one of the 12 accents>}`), or both. A field that is not sent keeps its saved value:

```json
{"locale": "ja", "theme": {"mode": "dark", "accent": "teal"}}
```

A save that succeeds returns the saved preferences and sends a `preferences` event to every open events stream of `/api/events`. The event's data is the same JSON as `GET`. The PC `PUT` passes the same write guard as the other PC writes (Host, Origin, `Sec-Fetch-Site: same-origin`, and `X-Agboard-Token`). Through the remote entrance the `PUT` needs the session and the CSRF token, like every other change.

A malformed JSON body is 400, as for other writes. A body with neither field, a field other than `locale` and `theme`, or a value that is not allowed is 422 `invalid_preferences`. There is no revision check: the last save wins.

### Phone notification settings

`GET` and `PUT /api/notification-settings` are on the local listener, and the remote entrance serves the same pair behind the session, as for the preferences (see [Entrance routes](./remote-routes.md)). The file behind them is described in [Shared files](./files.md#phone-notification-settings).

`GET` returns the saved settings, or the defaults with `revision` `0`:

```json
{
  "kinds": { "results": true, "questions": false, "history": false, "summary": true },
  "summary": { "intervalMinutes": 60 },
  "revision": 0
}
```

`PUT` takes a JSON body with `kinds`, `summary`, or both. `kinds` must carry `results`, `questions`, and `history`; `summary` may be left out and then reads as on. `questions` is part of the format, but no notification of that kind is sent: the phone gets results, history additions, and periodic summaries. `summary` carries `intervalMinutes`, one of `0` (off), `30`, `60`, `120`, or `240`; any other value is 422. It returns the same shape as `GET` with `revision` raised by one. The write guards are the same as for `PUT /api/preferences`.

A malformed JSON body is 400. An empty body, an unknown field, or a missing field is 422 `invalid_notification_settings`; a failed write is 500 `notification_settings_unavailable`. Nothing is saved on a refusal. There is no revision check: the last save wins.

### Periodic summaries

`GET /api/projects/{projectId}/summaries` returns `{"summaries": [...]}`, newest first (by the end of the window). Each entry is the document of one row of the project's summaries (see [Periodic summaries](./files.md#periodic-summaries)): `id`, `dismissed`, `from`, `to`, and `results` (`taskId`, `version`, `title`, `at`; `version` is absent on a summary written before it was recorded). Dismissed summaries are left out, and at most the newest 10 are returned; `?dismissed=include` lists every summary, dismissed ones too, without the limit. The rows are read on each request. Never cached.

`POST /api/projects/{projectId}/summaries/{summaryId}/dismiss` sets `dismissed` on the summary's line and returns `{"summary": {...}}`. It takes no body, is safe to repeat, and never removes the line. An unknown summary is 404 `message_not_found`, an unknown project 404 `project_not_found`, and a project ID that is not well formed 422 `invalid_value`. Both routes are on the board router, so the remote entrance serves them behind the session, and the write guards are those of every other change.

A summary the server just recorded, a dismissal, and a hand edit of the files each send `changed` for the project's `messages` resource with the `summary` facet.

### Lamp

Lamp is the status board of the agents' chats (Claude Code and Codex). The server keeps it in memory; when the server stops it is saved to `lamp-board.json` in the data area (owner-only) and read back by the next server if it was saved within ten minutes.

- `POST /api/lamp/events` takes one event or a list of them from `agboard lamp hook` on this PC and answers 204, or 400 when an event is not usable. It is a local route, open like `POST /api/notify`: the listener is on 127.0.0.1, the Host guard runs, and the body must be declared as JSON (`Content-Type: application/json`, otherwise 415), at most 16 KiB. The remote entrance does not serve it. An event carries `source`, `session`, `project` (the folder's name), `title` (the chat's name), `state` (`working`, `waiting`, `done`, `ended`), `reason`, `detail` (a tool name), `subagent`, `agent`, and `at`; never prompts, commands, or answers.
- `GET /api/lamp/sessions` answers `{"now": <ms>, "sessions": [...]}`: each card's `source`, `session`, `project`, `boardProject` (the ID of the board project whose bound folder holds the chat's folder, or null), `title`, `state`, `reason`, `detail`, `agent`, `since`, `startedAt`, and `subagents` (`type`, `since`). Subagent IDs stay on the server.
- `GET /api/lamp/stream` sends the same JSON as server-sent events, once on connecting and again after each change. An open stream keeps an automatic server running.

Both reads are on the board router, so the remote entrance serves them behind its session, and bounds the stream like `/api/events`.

### Project docs

These routes read the files in the project's `docs/` folder (`shared/projects/<projectId>/docs/`); none of them writes it, and a `PUT` to the file route is 405. They are on the board router, which the remote entrance serves behind its session, except `POST .../docs/open`, which only the local listener serves. A change to the docs on disk is announced by the SSE `docs` event, never by `changed` (see [Change notifications](../concepts/notifications.md#the-docs)). Paths are relative to `docs/`, use `/`, and are checked as described in [Security model](../concepts/security.md#project-docs). A project ID that is not 32 lowercase hexadecimal digits is 422 `invalid_value`.

| API | Contract |
| --- | --- |
| `GET …/docs/tree` | The folders and files under `docs/`, names only, as `{nodes, truncated}`. A file has `viewer`: `markdown` for `.md` and `.mdx`, `image` for `.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`, `.avif`, and `.svg`, and `other` for any other file, which the Docs list but do not show. A folder has no `viewer`. Folders come first, then files, each sorted by name ignoring case. Names that start with a dot, symbolic links, and names the path rules refuse are left out. A missing folder is an empty tree, not an error. At most 5,000 entries and 16 folder levels are listed; `truncated: true` says that a limit cut the listing short. |
| `GET …/docs/file?path=` | `{path, content, revision}`. `content` is the file's exact text, a BOM included. `revision` is `sha256:` and the hex SHA-256 of the file's bytes; the page compares it to tell whether a file changed. Only `.md` and `.mdx` files (any case) of at most 2 MiB that are valid UTF-8 are served. |
| `GET …/docs/assets?path=` | The bytes of a PNG, JPEG, WebP, GIF, AVIF, or SVG image of at most 10 MiB. `Content-Type` comes from the extension (`image/png`, `image/jpeg`, `image/webp`, `image/gif`, `image/avif`, `image/svg+xml`) and the response carries `X-Content-Type-Options: nosniff`. An SVG response also carries `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; sandbox`, so the file runs no script when its URL is opened on its own; the page shows it in an `<img>`, where script never runs. Every other type is 415 `docs_asset_type`. |
| `POST …/docs/open[?path=]` | No body. On the machine that runs the server, opens the project's `docs/` folder in the file manager, or, with `?path=`, that file in the app the computer uses for its type: `open` on macOS, `explorer` on Windows, and `xdg-open` elsewhere. The path is checked as a read checks it and must name an existing file of any type (400 `docs_path_invalid`, 404 `docs_not_found`). The program is started with the folder or file as its only argument, without a shell, and the route does not wait for it to finish. Answers 204. An unknown project is 404 `project_not_found`. A missing `docs/` folder, or a program that cannot be started (for example, `xdg-open` is not installed), is 500 `docs_open_failed`. It passes the write guard like other writes, because it starts a program. |

A tree:

```json
{"nodes":[{"name":"design","path":"design","kind":"dir","children":[{"name":"images","path":"design/images","kind":"dir","children":[]},{"name":"spec.md","path":"design/spec.md","kind":"file","viewer":"markdown"}]},{"name":"flow.png","path":"flow.png","kind":"file","viewer":"image"},{"name":"app.pen","path":"app.pen","kind":"file","viewer":"other"},{"name":"README.md","path":"README.md","kind":"file","viewer":"markdown"}],"truncated":false}
```

A file:

```json
{"path":"design/spec.md","content":"---\ntitle: Design\n---\n# Design\n","revision":"sha256:b9dc9fdb…"}
```

Failures use the usual error body. Their codes and statuses are in [Error codes](./errors.md#project-docs).

### Multipart task creation

`POST /api/projects/{projectId}/tasks/multipart` accepts exactly one `metadata` part containing JSON and zero or more `file` parts. Each file must have a matching `{id, name}` entry in `metadata.attachments`; normal attachment count, size, and media-type limits apply. For a regular task, metadata includes `requestId`, `title`, `description`, `assignee`, and optionally `draft` (`"human"` on a new task). For the short request form, send:

```json
{
  "requestKind": "simple",
  "description": "First line becomes the title\n\nFull request details",
  "epicId": "DESIGN",
  "attachments": [{"id": "<attachment-id>", "name": "sketch.png"}]
}
```

`epicId` and `attachments` are optional; omit the epic or use `null`, and use an empty attachments array when there are no images. A simple request accepts no `title`, `assignee`, `draft`, or `finalize` metadata. A simple request carries no acceptance condition, and an AI card cannot start in Todo without one, so the server refuses it with 409 `acceptance_required` and creates nothing; create the card with `POST /tasks` and its `acceptance` instead. The server would otherwise create an AI-owned Todo task, wraps the original text in a heading in the card's language (`## Original request` or `## 元の依頼`), and derives the title from the first non-empty line (up to 100 Unicode characters). It validates and stages the task and its images under the project lock, then publishes them together by renaming the completed task directory. Every accepted submission creates a new task and returns `201 {"task": …}`; the server does not compare content to detect duplicates. A task created with its own metadata continues to use `POST /tasks` or the regular multipart metadata; it does not become a simple request.

### Paging list endpoints

A list endpoint that returns its results in parts chooses the paging style by how the screen shows them.

| Screen | Style | Request and response |
| --- | --- | --- |
| Moves by page (page numbers, a "next page" button) | Offset | A start position and a count in, the rows of that range out. |
| Infinite scroll that keeps appending rows | Cursor (keyset) | An opaque `cursor` in, a `nextCursor` out. |

The archive list, on the PC and in the phone sheet, is an infinite scroll, so it uses a cursor. See [Archive pages](#archive-pages) for why a keyset suits appending. No endpoint uses offset paging yet.

### Archive pages

`GET /api/projects/{projectId}/archive` returns the archived tasks a page at a time, so a project with hundreds of them never sends them all at once.

| Part | Meaning |
| --- | --- |
| `limit` (query) | The page size, 1 to 200. The default is 50. Anything else is 422 `invalid_value`. |
| `cursor` (query) | The `nextCursor` of the previous page. Leave it out for the newest page. A value this endpoint did not hand out is 422 `invalid_value`. |
| `tasks` | The page's tasks, newest `archivedAt` first; tasks with the same time come with the larger ID first. Each is the card the Summary lists (no body text, full history, or attachment list; the Detail has them). |
| `epics` | Only the epics that the tasks on this page refer to. A task without an epic, or one whose epic is missing, has no label. |
| `total` | How many archived tasks the project has. |
| `nextCursor` | The cursor of the next page, or `null` after the last. |
| `project`, `version` | The project and the version of the snapshot that answered. |

The cursor is opaque to clients. It holds the last row's archive time and ID (URL-safe Base64 of `<nanoseconds>:<id>`), and the next page is every row that sorts after it. The cursor is a keyset, not an offset, as [Paging list endpoints](#paging-list-endpoints) prescribes for an infinite scroll, so a task archived or restored between two reads never makes a row repeat or hides one: a newly archived task sorts before the cursor and shows up when the first page is read again, and a restored one simply leaves the rows after the cursor. Each page is read from the project's current snapshot.

The web UI joins the pages with one hook, `useArchivePages` (`web/src/features/tasks/model/`), for both the PC list and the phone sheet. It appends each page, keeps a row once by ID, and asks for the next page when the last row enters the virtualized range. A live update reads the pages again from the newest one until they cover at least as many rows as were loaded, and swaps the whole list in one step; an answer to an older read is dropped, and updates that arrive during a refresh are coalesced into one more.

**Bulk archive.** The target IDs are fixed when the confirmation opens; the request never re-collects all Done tasks. Under the lock every unarchived target must still be Done. If any target moved or was deleted, the whole request is 409 `archive_targets_changed` and nothing changes. Targets that are already archived count as done, so a retry after a lost response never duplicates history. Targets are saved one at a time with a single reload and notification at the end; if a save fails partway, the saved targets stay archived and a retry handles the rest.

**Errors** carry `code`, `message`, and `reason`:

| Status | Meaning |
| --- | --- |
| 400 | Malformed JSON, an invalid `sections` query (`invalid_sections`), or an invalid docs path (`docs_path_invalid`). |
| 403 | A guard failed. |
| 404 | Project, task, epic, or periodic summary not found, or a docs file not found. |
| 409 | `task_status_changed`, `planned_version_changed`, `task_not_draft`, `invalid_state_for_draft`, `task_in_backlog`, `acceptance_required`, `task_is_draft`, `epic_is_draft`, `epic_in_use`, `epic_open_ended`, `epic_id_taken`, `task_not_archived`, `archive_targets_changed`. |
| 413 | Body over 1 MiB, or a docs file over its limit (`docs_too_large`). |
| 415 | A docs file that is not Markdown, or an image type the docs do not serve (`docs_not_markdown`, `docs_asset_type`). |
| 422 | Invalid ID syntax, input, or state rule; a docs file that is not UTF-8 (`docs_not_utf8`); or an invalid source file (`file_invalid`) with path, field, and reason. |
| 503 | The lock wait timed out. |
| 500 | Anything else, including `format_unsupported`, `file_unreadable`, and `file_error`. |

## First-run guide

| Method and path | Purpose |
| --- | --- |
| `GET /api/onboarding` | Whether this data area has seen the guide: `{ "formatVersion": 2, "status": "unseen" \| "completed" \| "skipped" }`. Read only. |
| `POST /api/onboarding/seen` | Record how the guide ended: `{ "outcome": "completed" \| "skipped" }`. Returns the same shape as `GET`. A later call replaces the earlier outcome. |

The write passes the write guard, and a body with an unknown field, a missing `outcome`, or any other value is refused with `invalid_value` (422). Both routes are on the board router, so the remote entrance serves them behind its session like the other board routes. The guide itself runs in the web UI; the server stores only this status. See [saving and recovery](../concepts/saving-and-recovery.md#the-first-run-guide-s-state).
