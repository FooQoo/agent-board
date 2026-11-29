# Web API

The HTTP API of `agpj serve`. How a request is handled, including the write guard, is described in [Server and web UI](../concepts/server-and-ui.md).

Task writes accept optional `X-Agpj-Language: en` or `ja` for generated history. The board sends its current UI language. Missing, repeated, or unsupported values fall back to the task body’s language. This affects only generated text for that request; explicit reasons and stored history stay unchanged. See [History](../concepts/history-and-decisions.md#history).

## Through the ngrok entrance

The ngrok entrance serves the board page and the routes below under the same paths, behind a passcode session instead of the local Host, Origin, and token checks. The page there holds no token. A change sends the session's CSRF token in `X-Agpj-Csrf`, and the session is opened with `/api/remote/session` and `/api/remote/unlock`. See [Entrance routes](./remote-routes.md#the-board-app-through-the-entrance) for those two routes and for what the entrance does not serve (the connection settings, `POST /api/notify`, and `docs/open`).

Each AI task in the Summary may include `assignedAgent` with the agent's `id` and `name`. A rename changes the displayed name and the affected Summary version. The agent list supplies connection state and role descriptions.

## Endpoints

| API | Contract |
| --- | --- |
| `GET /` | HTML with the write token in `meta[name=agpj-token]`. |
| `GET /api/projects` | `projects` (id, name, createdAt) and `catalogVersion`, without tasks. 200 even when empty. |
| `POST /api/projects/{projectId}/tasks` | Creates a Todo/Idle task from title, body, acceptance, `resultPlans`, assignee, and optionally `draft: "human"` (`"ai"` is 422 `invalid_value`). The server composes and validates the frontmatter. 201. |
| `POST /api/projects/{projectId}/tasks/multipart` | Creates a regular task with images, or an AI task from a short request with its optional epic and images, in one multipart submission. See below. |
| `PATCH /api/projects/{projectId}/tasks/{id}` | Updates title, body, acceptance, `resultPlans`, and optional `finalize: true` on a **draft** task. `draft` takes `"human"` or `null`; any other value, `"ai"` of earlier versions included, is refused (also in the multipart form). Body alone keeps the frontmatter; acceptance alone keeps the body; `description` with `body` is 422 `invalid_value`. Last write wins. Non-draft is 409 `task_not_draft`. |
| `PUT /api/projects/{projectId}/tasks/{id}/draft` | Sets `draft` (required): `"human"` makes the task a person's draft and `null` finalizes it. Any other value, `"ai"` included, is refused and nothing is written. With `discard: true` (only together with `null`) the draft is taken back without finalizing, and the history records `Discarded draft changes.`. A running task is 409 `invalid_state_for_draft`. |
| `POST /api/projects/{projectId}/tasks/send` | `{"taskIds": [int], "ack"?: bool}`. Acts as a person: sends the Backlog cards in `taskIds` to Todo in one save, each together with the other Backlog cards of its epic (a card without an epic goes alone; a draft epic, a card a person is editing, an archived card, and cards in Doing or Done are not pulled along), and answers `{sent, epics, changed}`. `sent` lists every card that moved, the asked ones and the ones that came along, in Backlog order; `epics` lists `{epicId, count}` for each epic, most cards first. History records one entry on each card that came along: `It moved to Todo as part of the epic's series.` An empty `taskIds` is 422 `invalid_value`; a card a person is editing among the asked ones is 409 `task_is_draft` and nothing moves. Open questions on any moved card need `ack: true` (409 `send_with_open_questions`). An agent's `agpj mv` never pulls siblings along. |
| `POST /api/projects/{projectId}/tasks/{id}/send` | `{"ack"?: bool}`. Acts as a person: sends a Backlog task to Todo, at the end of Todo, together with the other Backlog cards of its epic (as above), and answers `{task, sent, epics, changed}`. A task already out of the Backlog is `changed: false` and nothing is written, so a retry is safe. A plan with open questions is 409 `send_with_open_questions` until `ack: true`. A person's draft is 409 `task_is_draft`, an archived task 409 `task_archived`. History records `A person sent the task to Todo.` The CLI has no send command: `agpj mv <id> todo --actor human [--force]` applies these same rules through the same function. |
| `POST /api/projects/{projectId}/epics/{epicId}/send` | `{"taskIds"?: [int], "ack"?: bool}`. Acts as a person: sends the epic's Backlog tasks (or only `taskIds`) in one all-or-nothing save and answers `{epic, sent, changed}`, where `sent` lists the task IDs moved. A `taskId` that is not an open card of the epic is 422 `invalid_value`. Open questions need `ack: true` (409 `send_with_open_questions`); a person's draft epic is 409 `epic_is_draft` and a draft task 409 `task_is_draft`. |
| `PUT /api/projects/{projectId}/tasks/{id}/acceptance/{condition}` | `{"done": true\|false}` sets one condition as a person, with no version: the latest `TASK.md` is changed under the lock and the choice wins. Answers `{task, changed}`. An archived task is 409 `task_archived`; an unknown condition is 422 `invalid_argument`. |
| `POST /api/projects/{projectId}/tasks/{id}/external-edit/confirm` | `{"expectedDocumentVersion": "<version>"}` confirms the direct edit shown by the board. If the current document version differs, returns 409 `task_document_changed` and leaves it awaiting review. Answers `{task}`. |
| `GET`/`POST /api/projects/{projectId}/versions` | Read the project's versions, or list one by creating `docs/release/<name>.md` from the release-note template and issuing one Backlog card for writing its notes. `GET` answers `{versions, releaseVersion}` from the index; `POST {"name"}` answers the same with `changed`. See [Planned versions](#planned-versions). |
| `PUT /api/projects/{projectId}/versions/release` | `{"version": string \| null}` sets or clears the release version, listing a version that is not listed yet by creating its file. Answers `{versions, releaseVersion, changed}`. |
| `POST /api/projects/{projectId}/release-doc` | `{"version": string \| null}` generates the release document of that version, or of the release version for `null`, as `release doc` does. Answers `version`, `path` (`docs/release/VERSION.md`), `created`, `changed`, the counts `planned`, `verified`, `doneWithoutAcceptance` (planned Done cards with no acceptance conditions), `remaining`, `moved`, and `published` (the planned cards with a linked publication record, see [Version reports](../../guide/delegate/release-reports)). No release version is 422 `no_release_version`; damaged markers, or a file that changed while it was generated, are 409 `release_doc_refused`. Open the path through the Docs routes. |
| `PUT /api/projects/{projectId}/tasks/{id}/planned-version` | Sets one task's planned version as a person: `{"choice": "named" \| "release" \| "unset", "version"?, "expectedPlannedVersion"?}`. Answers `{task, changed}`. It also works on a Done or archived task. A stale `expectedPlannedVersion` is 409 `planned_version_changed`. See [Planned versions](#planned-versions). |
| `GET`/`POST /api/projects/{projectId}/agents` | Read the registered agents with their active connection (never the secret), or register one: `{"name", "role"?, "tool"?}`. Every agent in the answers has `tool`, `"codex"`, `"claude-code"`, or `null`; any other `tool` is 422 `invalid_value`. `POST` answers 201 with `{agent}`. `agent_name_taken` is 409. |
| `POST /api/projects/{projectId}/agents/default` | Creates the default agent for a project that has none. The response is `{agentId}`. An existing default is returned as-is. |
| `PATCH`/`DELETE /api/projects/{projectId}/agents/{agentId}` | Rename an agent or change its role or tool (`{"name"?, "role"?, "tool"?}`, and `tool` alone leaves the name and role as they are; the ID and every card's `agentId` stay), or delete it. `DELETE` is `agent_in_use` (409) while the agent has a Doing card or an active connection. |
| `POST /api/projects/{projectId}/agents/{agentId}/connect-code` | Local and remote entrances, with the same guards as the other writes (the page token locally; the passcode session, Origin, and CSRF token remotely). `{"switch"?: bool}` answers `{connectCode: {agentId, code, expiresAt}}`: a one-time code, valid for ten minutes, that a session exchanges with `agpj connect`. Without `switch` it is `agent_busy` (409) while the agent is connected; with `switch` the exchange replaces the connection and the old one gets `connection_replaced`. |
| `PUT /api/projects/{projectId}/tasks/{id}/agent` | Gives a task to an agent: `{"agentId": "A-1" \| null}`. When the assignment changes, the generation goes up and a running task goes back to waiting; assigning a task to the agent it already has does neither. An AI task always has an agent. Answers `{task}`. |
| `POST /api/projects/{projectId}/tasks/{id}/run` | Queues an AI task in Todo or Doing for immediate execution with the tool of the agent it is assigned to (`codex` or `claude-code`; a legacy AI task without an agent counts as the default agent's). Answers 202 `{workId, queued: true}`. A task with no agent, or whose agent has no tool, is 409 `{error}` and nothing is queued; so is a busy workspace, a rate-limited provider, or a task that already has queued or running work (the duplicate is refused under one lock, so two simultaneous requests queue it once). Sending a task from Backlog to Todo queues no work. |
| `POST /api/projects/{projectId}/tasks/{id}/run/stop` | A person stops the active run of the card (see [notes to a card](../concepts/agents.md#notes-to-a-card)). Answers 200 `{stopped, task, run}`: `stopped` is `true` when a run was interrupted and killed if it stayed, the card is then Paused with one history entry, and `run` is the run as it stands (`state` `ended`, `stopped` `true`). A card with no active run is left as it is: `stopped` is `false` and nothing changes. A run that is still starting, or one that did not leave, is 409 `{error}`. Only the board page can call it (403 without the page token). |
| `GET /api/projects/{projectId}/tasks/{id}/run` | The latest run started from the board for the task: `{state, workId, endedAt, exitCode, deniedTools, stopped, session}`. `stopped` is `true` when a person stopped that run. `state` is `none`, `queued`, `running`, or `ended`; while it is `running`, `session` is `{workId, phase, nativeId, pid, fingerprint, state}` for the one active session (`nativeId` is the provider's session id, `null` until it has printed one; `state` is the dispatch state), and otherwise `null`; `exitCode` is `null` when the process was killed by a signal, and `deniedTools` lists the tools a Claude Code run was denied. The **Run now** button polls it while the work is queued or running. |
| `GET /api/projects/{projectId}/epics/{epicId}/series` | The series of an epic (see [running an epic in order](../concepts/agents.md#epic-series)): `{state, stop, nextTaskId, activeTaskIds, startedTaskIds, updatedAt}`. `state` is `idle` (never started), `running`, or `stopped`; `stop` is `null` or `{kind, taskId, message}` with `kind` one of `question`, `paused`, `failed`, `no_tool`, `nothing_left`, `person`, or `error`; `nextTaskId` is the card the series would start next, and `activeTaskIds` are the cards queued or running. An unknown epic is 404. |
| `POST /api/projects/{projectId}/epics/{epicId}/series/start` | Starts the series, or continues a stopped one from where it stopped, and takes the first step at once. There is no confirmation: the press is the consent. A running series is left as it is. Answers 200 with the same body as the `GET`. Only the board page can call it (403 without the page token). |
| `POST /api/projects/{projectId}/epics/{epicId}/series/stop` | Marks the series stopped (`stop.kind` `person`) and stops the cards it started that are queued or running. Answers 200 with the same body as the `GET`. Only the board page can call it. |
| `POST /api/projects/{projectId}/epics/{epicId}/planned-version` | Sets the planned version of the tasks of an epic that the person left checked, or previews it with `dryRun`. Answers `{changed, unchanged, skipped, skippedReasons, dryRun}`. See [Planned versions](#planned-versions). |
| `PUT /api/projects/{projectId}/tasks/{id}/epic` | `{epicId: string \| null}`. Unknown EPIC-ID is 404 `epic_not_found`. |
| `POST /api/projects/{projectId}/tasks/{id}/move` | `taskStatus`, optional `reason`, and optional `fromStatus`, the status the page showed when the user chose the move. With `fromStatus`, a task that is no longer in that status is 409 `task_status_changed` and nothing is written; the body adds `currentStatus`, the status the task has now, so the page can show it and the user can move again from there. A person's move of a Backlog task to Todo is a send (the rest of its epic is not pulled along by this route; the board sends through the send routes); to Doing or Done it moves the card like any other and follows the rules of a send: a card in editing is 422 `task_is_draft`, and an open question gives 409 `send_with_open_questions` until the request carries `ack: true`. Moves by an agent are never made through this route; the CLI refuses them with `human_only` (to Todo) or `task_in_backlog` (to Doing or Done). The board and the phone screen send no `reason`, so the server generates one, and always send `fromStatus`; a refused move leaves the card where it is and the screen shows a short notice. |
| `POST /api/projects/{projectId}/tasks/{id}/agent-status` | Changes the run state within the state rules: in Doing only Idle to Running, Running to Paused, and Paused to Running. Any other change is 422 `invalid_state_change`, and a value other than `idle`, `running`, or `paused` (such as `ran` or `awaiting_answer`) is 422 `invalid_value`. Every task in a response carries the boolean `awaitingAnswer`. The web endpoint always acts as the person and ignores any supplied `actor`; the agent refusals (Paused and Doing to Todo are `human_only`, 403) apply to the CLI with `--actor ai`. The UI has no entry point for it. |
| `GET /api/projects/{projectId}/messages` | Questions and requests together, as `{messages}`, newest first. `status` is `open` (the default), `closed`, `withdrawn`, or `all`; `type` is `question` or `request`; `limit` is 1 to 500 (default 50). |
| `GET /api/projects/{projectId}/messages/{messageId}` | One message, as `{question}` or `{request}`. A question has `id`, `type`, `from`, `to`, `body`, `tasks`, `choices`, `recommendedChoiceId`, `reply` (`choiceId`, `choiceLabel`, `text`, `images` (the file names of the answer's pictures, in `attachments/` of the question), `via`, `at`, `acceptedAt`, or `null`; `acceptedAt` is `null` until an agent takes the answer in), `status` (`open`, `answered`, `withdrawn`), `referencedBy`, `createdAt`, and `withdrawnAt`. A request has `id`, `type`, `from`, `to`, `body`, `status` (`open`, `accepted`, `withdrawn`), `targetTaskId` (the card it is a note for, or `null`), `delivery` (`null` without a target; otherwise `{state, way, deliveredAt, acknowledgedAt}` with `state` `pending`, `delivered`, or `acknowledged`, and `way` `live`, `resume`, `hook`, `brief`, or `null`), `acceptedAt`, `withdrawnAt`, and `createdAt`. A request that started a plan also returns `plan` beside `request`: `workId`, `state` (`running` or `ended`), `startedAt` and `endedAt` (Unix seconds, `endedAt` is `null` while it runs), `exitCode`, and `created` (`epics` with `id` and `name`, and `tasks` with `id`, `title`, and `taskStatus`), the epics and tasks that appeared on the board since the run started. For a request that asked to go on to implementation, `plan` also has `implement` (`true`), `followUp` (the reason the board gave when it did not start a card, for example `The plan has several cards; sent to Backlog.`, or `null`), and `implementation` (`null` until the board starts the card, then the card's run as `GET …/tasks/{id}/run` returns it, with `taskId`). An unknown ID is 404 `message_not_found`. |
| `POST /api/projects/{projectId}/messages/answers` | `{answers: [{questionId, choiceId?, text?}]}`, with unknown fields refused. A question with choices needs a `choiceId`, a `text`, or both (a `text` alone is a valid answer with a `null` choice); one without needs a `text`. An unknown choice is 422 `choice_unknown`, and a request ID is 422 `message_type_mismatch`. All answers are saved together or none. When a question already has an answer or was withdrawn, nothing is saved and the response is 409 with `error`, `questionAnswered` and `questionWithdrawn` (the IDs), and `questions` (the recorded questions). An unknown question is 404 `message_not_found`. Returns `{questions}`. |
| `POST /api/projects/{projectId}/messages/answers/multipart` | The same answer with pictures, for one question. The body has a `metadata` part holding the JSON of `POST …/messages/answers` and image parts named `images.<questionId>`, each stored as `qa/<id>/attachments/<file name>` and listed in `reply.images`. Images are checked like a request's: PNG, JPEG, WebP, or GIF, at most 20 files and 50 MiB, unique plain names. An image whose name the question already holds is stored under the next free name (`image-2.png`) rather than replacing it, and `reply.images` lists the stored names. An answer list that names a question twice is 422 `invalid_value` before any image is read into an answer. One refused image saves nothing. An image part for a question that is not in `metadata` is refused. Returns the same `{questions}` and conflicts. |
| `POST /api/projects/{projectId}/messages/requests` | Sends a request to an agent. A multipart body with a `text` part, an optional `targetTaskId` part, an optional `plan` part (`true` or `false`), and any number of `images` file parts. An optional `stop` part (`true`) first stops the run of the card named by `targetTaskId` (required with it; 422 `invalid_value` otherwise, and with `plan`), and `text` is then optional: with text the answer is 201 `{stopped, task, run, request}` (the note is stored and not delivered by this request), without it 200 `{stopped, task, run}`; a stop that fails (409) stores nothing. With `targetTaskId` the request is a note in that card's inbox, as `message send --task` does. With `plan` set to `true` the request also starts its planning session, as `POST …/messages/{messageId}/plan` does; it cannot be combined with `targetTaskId` (422 `invalid_value`). An optional `implement` part (`true` or `false`, only with `plan`; 422 `invalid_value` without it) asks the planning session to make one small card directly in Todo and the board to start it as "Run now" does, as long as the plan needs only that one card (see [Going on to implementation](../concepts/agents.md#request-implementation)). When the planning session cannot start (see below) the answer is 409 and the request is not saved. A card that is Done or archived is 400 `note_target_closed`, an unknown card is 404 `task_not_found`, and a value that is not a card number is 422 `invalid_value`. An optional `ifAwaiting` part (`answer`, the default, or `withdraw`) says what the request means when the card waits for an answer (it has an open question): `answer` records the text and images as the free-text answer to the card's open question with the lowest number and returns 200 `{answered}` (the question, now answered; no request file is written), and `withdraw` withdraws that question, keeps the request as a note, and returns 201 `{request, withdrawnQuestionId}`. Any other card, and a request with no card, returns 201 `{request}`. Any other `ifAwaiting` value is 422 `invalid_value`. A note for an AI card that is not running and has a saved provider session resumes that session at once (see [notes to a card](../concepts/agents.md#notes-to-a-card)): the 201 body then has `resumedWorkId` and the note is `delivered` with way `resume` (every pending note of the card goes in the same run). A note for a card whose run is a live Claude Code session is typed into that session instead (Claude Code: a user message; Codex: a steer of the running turn; see [notes to a card](../concepts/agents.md#notes-to-a-card)): the 201 body has `liveWorkId` and the note is `delivered` with way `live`. When the delivery fails after the note was stored (the session's input closed in the meantime), the 201 body has `deliveryRefused` with the reason and the note stays pending for the hook. When the session would be resumed but cannot be (the assignee has no tool or now uses another tool, another run of the card is queued or running, or the workspace is in use), the answer is 409 `{error}` with the reason and nothing is stored. A note for an AI card that is not running and has a saved provider session resumes that session at once (see [notes to a card](../concepts/agents.md#notes-to-a-card)): the 201 body then has `resumedWorkId` and the note is `delivered` with way `resume` (every pending note of the card goes in the same run). When the session would be resumed but cannot be (the assignee has no tool or now uses another tool, another run of the card is queued or running, or the workspace is in use), the answer is 409 `{error}` with the reason and nothing is stored. |
| `GET /api/projects/{projectId}/tasks/{id}/notes` | The notes in the card's inbox: `{taskId, notes}`, oldest first, each a request as above with its `delivery`. Every note sent to the card is listed, whatever its state; a withdrawn one is left out. The card detail stream does not carry them. An unknown task is 404 `task_not_found`. |
| `GET /api/projects/{projectId}/messages/{messageId}/attachments/{name}` | An image sent with a request. A request body refers to its images as `![alt](attachments/<name>)`; `<name>` is the file name. Returns the image with its type taken from the file (PNG, JPEG, WebP, or GIF), `Cache-Control: no-store`, and `X-Content-Type-Options: nosniff`. A name that is not a plain file name (a path, `..`, a leading dot), a file that is not there, a file that is not an image, and a symbolic link are 404 `attachment_not_found`; an unknown message is 404 `message_not_found`. Read-only; it is also served through the entrance. |
| `POST /api/projects/{projectId}/messages/{messageId}/plan` | Starts the planning session of an open request that has no target card, and accepts the request for it. The session is the project's default agent working with that agent's tool; it asks its questions with `message ask` and registers an epic and its tasks in the Backlog, then ends. Returns 202 `{workId, requestId, queued}`. It is 409 with an `error` reason when the default agent has no tool, when the message is a question, has a target card, or is not open, when the request already started a plan, and when no session can start now (another session is running, the workspace is in use, or the provider is rate limited). |
| `POST /api/projects/{projectId}/messages/{messageId}/withdraw` | A person withdraws a request and gets `{request}`. A question is 403 `ai_only`; a request that was accepted is 409 `message_closed`, and one already withdrawn is 409 `request_withdrawn`. Accepting a request or an answer has no endpoint: only the CLI does it. |
| `DELETE /api/projects/{projectId}/tasks/{id}` | Deletes archived tasks only; others are 409 `task_not_archived`. 204, or 404 when already gone. |
| `GET …/tasks/{id}/results` | The task's results, oldest first, with the task's plans: `{taskId, results, resultPlans}`; each plan carries `deliveredResultVersion` (`null` until a result delivers it); each result has the fields in [Results](./files.md#results), including `title`. An unknown task is 404 `task_not_found`. Results are also in the `results` array of every task object the API returns. The Summary and Detail streams do not carry them. |
| `POST …/tasks/{id}/results` | Records a publication of the task in a version, or a delivery of a result plan; it adds no image (use `result add --file` for images). The JSON body is `{summary, title?, key?, link?, final?, plan?, published?}`; other fields are 422/400. With `published` (a version name, validated like `version add`) it records a publication: `link` is required, `final` and `plan` are refused, the summary gains a first line `Published: <published>`, and the result is a progress result. With `plan` (`RP-<n>`, a plan of this task) it delivers that plan as `result add --plan` does: `summary` may be left out and then reads as the plan's content, the title defaults to the plan's content, a final plan makes the result final, and `final: true` with an intermediate plan is 422 `invalid_value`. An unknown plan is 404 `result_plan_not_found`; a plan a saved result already delivers is 409 `result_plan_delivered`. Task objects carry `deliveredResultVersion` on each of `resultPlans`. A Done task takes a publication, and takes a final result only when it has none yet; any other result is refused with `task_is_done`, except that a retry of a recorded result succeeds. An archived task (`task_archived`) or a draft (`task_is_draft`) does not. Returns 201 `{task, result, created}`, or 200 with `created: false` when the same record (same `key`, by default the same content) already exists. |
| `…/tasks/{id}/attachments`, `…/attachments/{attachmentId}` | Task images (GET, POST, DELETE), matched by ProjectId, task ID, and attachment ID. |
| `GET`/`POST /api/projects/{projectId}/epics` | List and create epics (id, name, color, draft, document or body). No `acceptance` input. 201. |
| `GET`/`PATCH`/`DELETE /api/projects/{projectId}/epics/{epicId}` | Read, or update name, color, draft, document or body, and the task order (`waves`, a list of task ID lists). Keeps the body and unknown metadata. The update does not refuse a draft epic; the CLI does (`epic_is_draft`). `draft: null` releases a person's draft, and nothing is recorded because an epic has no history. Saves `EPIC.md` before `epic.json`. `DELETE` answers 204; it is refused with 409 `epic_in_use` while any task, archived ones included, names the epic. |
| `…/epics/{epicId}/attachments`, `…/{attachmentId}` | Epic images. |
| `POST …/tasks/{id}/archive`, `POST …/tasks/{id}/restore` | No body. Repeating either on a task already in that state returns the same task unchanged. |
| `POST …/tasks/archive-done` | `{ids: number[]}`; empty, duplicate, or invalid IDs are 422. Returns `{tasks, archivedCount}`. |
| `GET /api/projects/{projectId}/archive` | One page of the archived tasks. See [Archive pages](#archive-pages). |
| `GET /api/projects/{projectId}/summary` | The list data for the board: project, `version`, tasks, epics, and problems, without any body text. See [Summary and Detail](#summary-and-detail). |
| `GET /api/projects/{projectId}/sessions` | The agent sessions attached to the project and their counts. See [Attached sessions](#attached-sessions). Never cached. |
| `POST /api/projects/{projectId}/sessions/touch` | Counts the external session named in the headers for five minutes. Sent by every `agpj` command and hook; 204 always. Local listener only. See [Attached sessions](#attached-sessions). |
| `GET /api/projects/{projectId}/tasks/{id}/detail` | One task's body, acceptance conditions, and history as an NDJSON stream. Archived tasks are read the same way. |
| `GET /api/projects/{projectId}/epics/{epicId}/detail` | One epic's document as an NDJSON stream. |
| `GET /api/projects/{projectId}/docs/tree`<br>`GET /api/projects/{projectId}/docs/file`<br>`GET /api/projects/{projectId}/docs/assets`<br>`POST /api/projects/{projectId}/docs/open` | The project's documents in `docs/`, read-only: the folder tree, one Markdown or MDX file, an image, and opening the folder or a file in the computer's own app. See [Project docs](#project-docs). |
| `GET /assets/{name}` | Only the content-named scripts and stylesheets listed in the table generated by `build.rs`; others are 404. Immutable caching, gzip when `Accept-Encoding` allows it, `Vary: Accept-Encoding`. |
| `GET /docs-sandbox`<br>`GET /docs-sandbox/{name}` | The page that runs a document's MDX, and its content-named script (any other name is 404). A fixed page with no token and no board data. It has its own `Content-Security-Policy`: `default-src 'none'; script-src 'self' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'`, and `X-Content-Type-Options: nosniff`. The board embeds it in an iframe with `sandbox="allow-scripts"`. See [MDX in the Docs](../concepts/security.md#mdx-in-the-docs). |
| `GET /api/events` | SSE: `ready` after subscribing with the board's build ID (`{"build":"<16 hex>"}`), `changed` with the changed resources (see [Change events](#change-events)), `preferences` after a saved language or theme change (the same JSON as `GET /api/preferences`), `mode` after a project's mode changes (see [Project mode](#project-mode)), a keep-alive comment every 15 seconds. |
| `GET /api/preferences` | The saved language and color theme: `locale`, `theme` (`mode`, `accent`), and `revision`. A missing or unreadable file gives the defaults. Never cached. See [Display preferences](#display-preferences). |
| `PUT /api/preferences` | Saves the `locale`, `theme`, or both, from the JSON body, and returns the same shape as `GET` with `revision` raised by one. Unknown fields and invalid values are 422 `invalid_preferences`; a failed write is 500 `preferences_unavailable`. A refused or failed save leaves the saved value unchanged. |
| `GET /api/projects/{projectId}/mode` | The project's interaction mode in effect now: `mode` (`sparring`, `sleep`, or `brainstorm`), `modeSource` (`manual` or `schedule`), `since` (when a manual mode was set), `until` (the end of the daily window, while it holds the project asleep), `target` (`{type, id}`, only while the mode is brainstorm), `manual` (the mode set by hand, if any), and `schedule` (`{enabled, start, end}`, if one was saved). A project with no saved mode reads as `{"mode": "sparring", "modeSource": "manual"}`. Never cached. 404 `project_not_found` for a project that does not exist. See [Project mode](#project-mode). |
| `PUT /api/projects/{projectId}/mode` | Saves exactly one of `{"mode": "sparring"}`, `{"mode": "sleep"}`, `{"mode": "auto"}` (forget the manual mode so the schedule decides), `{"mode": "brainstorm", "target": {"type": "epic" | "task", "id": "<EPIC-ID or task number>"}}` (exactly these two fields; it checks the target, saves the mode, and sends the agent a request that starts the brainstorm, like `agpj mode brainstorm --target`; an epic that does not exist is 404 `epic_not_found`, a missing task 404 `task_not_found`, an archived one 409 `task_archived`, and a task target whose `id` is not a number is 422 `invalid_value`), or `{"schedule": {"enabled": true, "start": "23:00", "end": "08:00"}}` (two different `HH:MM` times), and returns the same shape as `GET`. Any other body is 422 `invalid_mode`; a failed write is 500 `mode_unavailable`. |
| `GET /api/projects/{projectId}/summaries`<br>`POST /api/projects/{projectId}/summaries/{summaryId}/dismiss` | The project's periodic summaries, newest first, and dismissing one. See [Periodic summaries](#periodic-summaries). |
| `GET /api/notification-settings` | Which notifications the phone receives: `kinds`, `summary`, and `revision`. A missing or unreadable file gives the defaults. Never cached. See [Phone notification settings](#phone-notification-settings). |
| `PUT /api/notification-settings` | Saves the `kinds` group, the `summary` group, or both from the JSON body, and returns the same shape as `GET` with `revision` raised by one. Invalid bodies are 422 `invalid_notification_settings`; a failed write is 500 `notification_settings_unavailable`. |
| `POST /api/notify` | Asks every client to re-fetch. Changes no data and needs no token. 204. |
| `GET /api/health` | `ok` and `pid`. |
| `GET /api/monitor-connections` and the routes under it | The ngrok remote connection. See [Remote connection](#remote-connection). |

### Planned versions {#planned-versions}

The board changes a project's versions and the version each task is planned for through the routes below. Only a person uses them, so the actor is always the person. They take the same write guard as every other write, and the entrance routes serve them behind the passcode session. For what is stored, see [Planned versions](./files.md#planned-versions).

- **Versions.** `GET …/versions` and the `POST`/`PUT` that change them answer `versions` (the stems of the `*.md` files directly in the project's `docs/release/`, in natural order, newest first) and `releaseVersion` (`null` when none is set, or when its file is missing). A name is 1 to 64 characters with no whitespace, control, or file-name characters (`/ \ : * ? " < > |`) and no leading dot, and may be non-ASCII; anything else is 422 `invalid_value`. A project lists at most 200 versions. `POST …/versions` with a listed name, and `PUT …/versions/release` with the value already set, change nothing and answer `changed: false`; an existing version file is never overwritten. A new version's file is a copy of `docs/release/TEMPLATE.md`, and the call also creates one Backlog card for the AI to write the release notes, once per version (see [Planned versions](./files.md#planned-versions)). Adding a version never changes `releaseVersion`.
- **One task.** `choice` is `named` (with `version`, which the project must list), `release` (the project's release version, stored as its name), or `unset`. A `version` with another choice, a missing `version`, an unlisted version, and `current` without a release version are 422. An archived task is 409 `task_archived`; a draft or Done task can be changed by a person. The same value again is `changed: false` and writes no history.
- **Conflicts.** `expectedPlannedVersion` is the planned version the page showed, `null` for none. When the task has another one now, nothing is written and the answer is 409 `planned_version_changed` with `currentPlannedVersion` beside `error`, so the page can show it and read again. Leave the field out to save the choice over the latest file.
- **One epic.** `{"choice", "version"?, "scope": "unplanned-only" \| "all", "taskIds": [int], "dryRun"?: bool}`. Only the listed tasks are looked at, and each must belong to the epic (otherwise 422 `invalid_value` and nothing is written), so the page sends the rows the person left checked. Archived and Done tasks are skipped for every actor, because a shipped version is not rewritten; with `unplanned-only`, a task that already has a version is skipped too. `changed`, `unchanged`, and `skipped` list task IDs, and `skippedReasons` maps each skipped ID to `archived`, `done`, or `planned`. Each task is saved on its own, so a failure part way leaves the earlier tasks changed and a retry finishes the rest.
- **Preview.** With `dryRun: true` the server runs the same rules and writes nothing, so `changed` is what the real request would change. The page asks the server instead of working it out from the Summary, so the preview cannot disagree with the write, and a card changed by another client since the last refresh is counted correctly.

### Summary and Detail

The board reads a project in two steps. The Summary lists everything a card or a list row shows. The Detail streams what is read only when a card or an epic opens. The same routes are served through the ngrok entrance behind the passcode session; see [Entrance routes](./remote-routes.md). A project ID in the path selects what is read. It is not an access right.

The shapes below are fixed by the Rust types in `src/server/contracts/` and by the golden examples in `tests/fixtures/data-layer/`, which the Rust and TypeScript tests both read.

**Summary.** `GET …/summary` returns `project` (`id`, `name`, `versions`, `releaseVersion`), `version`, `tasks`, `epics`, `questions`, `messages`, and `problems`. The response never holds a body, acceptance text, history, epic document, or image bytes. It is built from the projection in the index, so no file is read for it. Archived tasks are not listed (the epics count them). `version` is a hash of the parsed data and is also the `ETag` (`"<version>"`); a request whose `If-None-Match` names it (a list, a weak tag, or `*` also match) gets `304` with no body. A missing project is 404 `project_not_found`, a malformed ID is 422 `invalid_value`, and a project whose `project.json` cannot be read gets that file's error.

| Item | Fields |
| --- | --- |
| Task | `id` (integer), `title`, `taskStatus`, `agentStatus`, `assignee`, `draft`, `position`, `epicId` (or `null`), `acceptance` (`done`, `total`), `acceptanceError`, `plannedVersion` (or `null`), `createdAt`, `updatedAt`, `taskStatusChangedAt`, `agentStatusChangedAt`, `questionIds`, `openQuestionIds`, `pendingRequestId`, `pendingReason`, `pendingChoices`, `onboardingSample` (only on cards written by earlier releases' guide), and `detailVersions` (`document`, `history`). The names match the board's `Task`. |
| Epic | `id` (string), `name`, `color`, `draft`, `waves` (the task IDs as a list of waves, for example `[[566],[572],[569,570,571]]`; empty when the epic sets none), `wavesError` (the stored order cannot be read, so `waves` is ignored), `progress` (`todo`, `doing`, `done`, `archived`, `total`, and `backlog` when it is not 0), and `detailVersions` (`document`). |
| Question | The open questions in ID order: `id`, `title` (the first non-empty line as plain text, without Markdown marks, up to 200 characters), `recommendedChoiceId`, `referencedBy` (the unarchived tasks that refer to it), and `createdAt`. The full text is read with `GET …/messages/{messageId}`. |
| Message | The open questions and requests in one shape, oldest first (ties by ID): `id` (`Q-<n>`), `type` (`question` or `request`), `from`, `to` (`ai` or `human`), `turn` (who has to act: `ai`, `human`, or `null` for one that is over), `title`, `createdAt`, `tasks` (the task numbers it concerns; a request has none), and `epicId` (or `null`). A question's turn is `human` while it is open and `ai` once it is answered but no agent has accepted the answer; an answered question stays listed until then. A request's turn is `ai`. A question whose answer was accepted, an accepted request, and a withdrawn message are left out, so a listed message always has a `turn`. `questions` stays for the screens that still read it. |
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
  {"resource": "task", "id": 302, "facets": ["summary", "request", "history"]},
  {"resource": "epic", "id": "EPIC-1", "facets": ["document"]},
  {"resource": "project", "id": "…", "facets": ["deleted"]}
]}
```

| Field | Meaning |
| --- | --- |
| `instanceId` | One value per server start. A new value tells a client that `seq` began again. |
| `seq` | An integer that grows by one per `changed` within an instance. A gap means an event was missed. |
| `projectId` | The project the changes belong to. The stream carries every project and the page ignores the others. |
| `changes[].resource` | `task`, `epic`, or `project` (the project list changed: created, renamed, deleted). |
| `changes[].id` | An integer for a task, a string for an epic and for a project. |
| `changes[].facets` | A non-empty list without repeats. `summary`: title, status, position, epic, pending question, acceptance counts. `request`: the question the task waits on changed (asked, answered, withdrawn, linked, or unlinked); only for a task, always with `summary`. `document`: the body and acceptance text. `history`: the history. `deleted`: the resource is gone. A project has only `summary` or `deleted`. Moving a task to the archive, or restoring it, is a `summary` change. |

A client that sees a gap in `seq`, a new `instanceId`, or an event it does not know drops the Summary and the related cached details. `ready` and `preferences` are unchanged.

The server compares the parsed data before and after every reload, so a save that changes nothing the Summary or a Detail shows sends no event. A file that cannot be parsed changes every facet of its resource. A stream that fell too far behind gets `resync` (`{"instanceId", "seq"}`, the newest number) instead of the events it missed, and the client fetches everything again.

### Attached sessions

`GET /api/projects/{projectId}/sessions` lists the agent sessions that wait on a project, for tools that show attached sessions. A session is attached while a `wait --until task` command of it holds an `/api/events` stream open, and for five minutes after any `agpj` command or hook of it reached the server. The same route is served through the ngrok entrance behind the passcode session, like the other reads. It carries no paths, process IDs, or environment values.

```json
{
  "sessions": [
    {
      "id": "claude:0a1b2c3d4e5f6071",
      "tool": "claude-code",
      "origin": "external",
      "connectedAt": "2026-11-19T01:00:00Z",
      "lastSeenAt": "2026-11-19T01:12:30Z",
      "state": "connected"
    }
  ],
  "counts": {
    "total": 1,
    "connected": 1,
    "byTool": { "claude-code": 1, "codex": 0, "unknown": 0 },
    "byOrigin": { "board": 0, "external": 1 }
  }
}
```

- `tool` is `claude-code`, `codex`, or `unknown`. `origin` is `external`: the board starts no sessions.
- `state` is `connected` while a stream is open. Otherwise it is `grace`: for 30 seconds after the last stream closed (so the gap between one wait and the next does not make the count flicker), and for five minutes after the last `agpj` command or hook of the session reached the server, whichever ends last. A session in grace still counts in `total` and the other counts; `connected` counts only open streams, so a session that uses the board without waiting is never `connected`. After both periods the session is gone. `lastSeenAt` is the current time while connected, else the time of the last closed stream or the last command. A session that reconnects or runs another command in time is the same session and keeps its first `connectedAt`.
- Sessions are ordered by `connectedAt`. A malformed project ID is 422 `invalid_value`; a project with no sessions (or one that does not exist) has an empty list.
- The server keeps the registry in memory only. After a restart it is empty and fills again as the waits reconnect and the commands run. The list is read on request; the UI polls it, and no event announces a change.

How a session names itself: a command that waits for tasks sends four headers with its `GET /api/events` request, and every other command or hook sends the same four with `POST /api/projects/{projectId}/sessions/touch` (the project in the headers must be the one in the path). A request without a valid set is simply not counted.

| Header | Value |
| --- | --- |
| `X-Agpj-Session` | The session key: 1 to 64 characters of `A-Z a-z 0-9 . _ : -`. |
| `X-Agpj-Session-Project` | The project's ID. |
| `X-Agpj-Session-Tool` | `claude-code`, `codex`, or `unknown`. |
| `X-Agpj-Session-Origin` | `board` or `external`. |

`AGPJ_SESSION_GRACE_MS` replaces the 30-second grace period with a number of milliseconds; tests use it. The five-minute access window is fixed.

### Remote connection

These routes exist only on the local listener (`127.0.0.1`); the ngrok entrance never serves them. A read must come from the local page: a foreign Host, cross-site `Sec-Fetch-Site`, or foreign Origin is 403. The writes pass the same browser write guard as other writes.

| API | Contract |
| --- | --- |
| `GET /api/monitor-connections` | The current state, described below. Never holds a secret. |
| `PUT /api/monitor-connections/settings/ngrok` | Saves `{enabled, revision, provider?, domain?}` and returns the state. `provider` is optional: left out, the saved provider is kept; otherwise it is `ngrok` or `tailscale`, or the answer is 422 `invalid_provider`. `revision` must be the one last read. `domain` is optional: left out, the saved domain is kept; an empty string clears it; otherwise it must be a bare host name (no scheme, path, port, or wildcard) and is saved lower-cased, or the answer is 422 `invalid_domain`. Unknown fields are 422 `invalid_value`; a stale revision is 409 `revision_conflict`; a failed save is 500 `save_failed` and changes nothing. Saving while the tunnel runs does not replace it; only a start does. |
| `POST /api/monitor-connections/transports/ngrok/start` | Starts the connection and answers 202 with the state (usually `starting`). The optional body is `{token, save}`. `token` is held in memory only; `save: true` also stores it in the PC's secure storage (the OS credential store) and needs a `token`. A disabled setting is saved as enabled first. A start while the tunnel runs replaces it and makes a new passcode. |
| `POST /api/monitor-connections/transports/ngrok/stop` | Stops the connection, saves it as disabled, and answers 200 with the state. |
| `GET /api/monitor-connections/devices` | The registered devices, the one seen last first: `{"devices":[{"id","label","createdAt","lastSeenAt"}]}`. Never holds a token or its digest. Works while the connection is paused. |
| `DELETE /api/monitor-connections/devices/{id}` | Unregisters a device and answers 200 with the devices that are left. Its live sessions and open event streams end at once. An unknown id is 404 `device_not_found`; if the list cannot be saved nothing changes and the answer is 500 `save_failed`. |
| `DELETE /api/monitor-connections/token` | Removes the token saved in the secure storage and answers 200 with the state. Removing nothing is not an error. |

The state object has these fields:

| Field | Meaning |
| --- | --- |
| `status` | `disabled`, `needs_config`, `starting`, `ready`, `reconnecting`, `failed`, or `stopping`. |
| `url` | The public HTTPS address once `ready`; otherwise `null`. |
| `revision` | The settings revision, for `PUT`. |
| `settings` | `enabled`, `provider` (`ngrok` or `tailscale`), and `domain` (the saved ngrok domain, or `null`). |
| `activeProvider` | The provider of the connection that is `starting`, `ready`, or `reconnecting`; otherwise `null`. It can differ from `settings.provider`, which is only what is saved: saving another provider does not touch a live connection, and a start is what replaces it. A client that wants the saved provider to be the live one starts when `activeProvider` differs from it. |
| `domainEnv` | The domain from `AGPJ_NGROK_DOMAIN`, or `null`. When it is set, a start uses it instead of `settings.domain`. |
| `tokenConfigured` | Whether a start would find a token. |
| `tokenSource` | `env` (`NGROK_AUTHTOKEN`), `keychain` (the secure storage), `session` (typed for this run), or `null`. Never the value. |
| `keychainAvailable` | Whether this PC has a secure storage (the OS credential store) that can hold a token. |
| `keychainTokenSaved` | Whether a token is saved in the secure storage, even if another source is used. |
| `failure` | `null`, or one of `connect_failed`, `endpoint_failed`, `public_url_invalid`, `internal`, `config_unreadable`, `config_invalid`, `tailscale_not_installed`, `tailscale_not_logged_in`, `tailscale_https_disabled`, `tailscale_serve_failed`, `tailscale_serve_busy`. |
| `passcode` | The 4-digit passcode of the running connection, for the PC to show. Present only while `status` is `ready`; omitted when the connection is starting, stopped, or failed. It is the one secret this API returns. |

A start reports its progress through this state; poll `GET` until `status` leaves `starting`. The token, the count of wrong guesses, and sessions never appear in any response or in the settings file, and the passcode appears only here (and on the `serve` startup line). The settings are stored as described in [Shared files](./files.md#monitor-connection-settings). The error codes are in [Error codes](./errors.md#remote-connection).

### Display preferences

`GET` and `PUT /api/preferences` are on the local listener, and the ngrok entrance serves the same pair behind the session (see [Entrance routes](./remote-routes.md)). The file behind them is described in [Shared files](./files.md#display-preferences).

`PUT` takes a JSON body with `locale` (`en` or `ja`), `theme` (`{"mode": "light" | "dark", "accent": <one of the 12 accents>}`), or both. A field that is not sent keeps its saved value:

```json
{"locale": "ja", "theme": {"mode": "dark", "accent": "teal"}}
```

A save that succeeds returns the saved preferences and sends a `preferences` event to every open events stream of `/api/events`. The event's data is the same JSON as `GET`. The PC `PUT` passes the same write guard as the other PC writes (Host, Origin, `Sec-Fetch-Site: same-origin`, and `X-Agpj-Token`). Through the ngrok entrance the `PUT` needs the session and the CSRF token, like an answer.

A malformed JSON body is 400, as for other writes. A body with neither field, a field other than `locale` and `theme`, or a value that is not allowed is 422 `invalid_preferences`. There is no revision check: the last save wins.

### Project mode

`GET` and `PUT /api/projects/{projectId}/mode` read and save the project's interaction mode, the same entry that `agpj mode` writes to `<data_dir>/.internal/modes.json` (see [Sleep mode](../concepts/agents.md#sleep-mode)). The local listener serves them, and the ngrok entrance serves the same pair behind the session (see [Entrance routes](./remote-routes.md)). The `PUT` passes the same write guard as the other PC writes; through the entrance it needs the session and the CSRF token. The body has exactly one field (see the table above); an unknown field or value is 422 `invalid_mode`, malformed JSON is 400, and the last save wins. A brainstorm `PUT` uses the same `start_brainstorm` as the CLI (see [Brainstorm mode](../concepts/agents.md#brainstorm-mode)); a `PUT` whose body does not match one of the shapes, including a brainstorm without a `target`, is 422 `invalid_mode`. While the mode is brainstorm, the `mode` event carries the same `target`. While the mode in effect is sleep, the `GET` body, the `PUT` reply, and the `mode` event also carry `heldCount`, the number of held questions; a `PUT` that leaves sleep releases them first, and the board hides held questions from the message list.

The CLI changes the mode in another process, so `/api/events` compares the saved modes once a second for every open stream and sends a `mode` event when one differs from what that stream last saw. The data is `{"projects": {"<projectId>": {…the same JSON as GET…}}}`, with only the projects that changed. The comparison includes the clock, so the start and the end of a daily window are announced although no file changed; a project whose entry is gone is sparring. Nothing is sent for the state at connection time, and a `mode` event is never `changed`: the board's `seq` and versions do not move. A save through the `PUT` reaches the other open pages the same way. After a reconnect the board reads the modes it shows again.

### Phone notification settings

`GET` and `PUT /api/notification-settings` are on the local listener, and the ngrok entrance serves the same pair behind the session, as for the preferences (see [Entrance routes](./remote-routes.md)). The file behind them is described in [Shared files](./files.md#phone-notification-settings).

`GET` returns the saved settings, or the defaults with `revision` `0`:

```json
{
  "kinds": { "results": true, "questions": true, "history": false, "summary": true },
  "summary": { "intervalMinutes": 60 },
  "revision": 0
}
```

`PUT` takes a JSON body with `kinds`, `summary`, or both. `kinds` must carry all of its fields (`results`, `questions`, `history`; `summary` may be left out and then reads as on). `summary` carries `intervalMinutes`, one of `0` (off), `30`, `60`, `120`, or `240`; any other value is 422. It returns the same shape as `GET` with `revision` raised by one. The write guards are the same as for `PUT /api/preferences`.

The periodic status notification and the card state change notifications were removed. A page that is still open from an older version may send their old fields: `stateChanges` and `periodic` are accepted and ignored, and `kinds.stateChanges` is accepted and ignored too. A body that carries only those removed fields has nothing to save and is 422. `GET` never returns them.

A malformed JSON body is 400. An empty body, an unknown field, or a missing field is 422 `invalid_notification_settings`; a failed write is 500 `notification_settings_unavailable`. Nothing is saved on a refusal. There is no revision check: the last save wins.

### Periodic summaries

`GET /api/projects/{projectId}/summaries` returns `{"summaries": [...]}`, newest first (by the end of the window). Each entry is one line of the project's `notify/` files (see [Periodic summaries](./files.md#periodic-summaries)): `id`, `dismissed`, `from`, `to`, and `results` (`taskId`, `version`, `title`, `at`; `version` is absent on a line written before it was recorded). Dismissed summaries are left out, and at most the newest 10 are returned; `?dismissed=include` lists every line, dismissed ones too, without the limit. The files are read on each request, so a hand edit shows at once. Never cached.

`POST /api/projects/{projectId}/summaries/{summaryId}/dismiss` sets `dismissed` on the summary's line and returns `{"summary": {...}}`. It takes no body, is safe to repeat, and never removes the line. An unknown summary is 404 `message_not_found`, an unknown project 404 `project_not_found`, and a project ID that is not well formed 422 `invalid_value`. Both routes are on the board router, so the ngrok entrance serves them behind the session, and the write guards are those of every other change.

A summary the server just recorded, a dismissal, and a hand edit of the files each send `changed` for the project's `messages` resource with the `summary` facet.

### Project docs

These routes read the files in the project's `docs/` folder (`shared/projects/<projectId>/docs/`); none of them writes it, and a `PUT` to the file route is 405. They are on the board router, which the ngrok entrance serves behind its session, except `POST .../docs/open`, which only the local listener serves. A change to the docs on disk is announced by the SSE `docs` event, never by `changed` (see [Change notifications](../concepts/notifications.md#the-docs)). Paths are relative to `docs/`, use `/`, and are checked as described in [Security model](../concepts/security.md#project-docs). A project ID that is not 32 lowercase hexadecimal digits is 422 `invalid_value`.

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

`epicId` and `attachments` are optional; omit the epic or use `null`, and use an empty attachments array when there are no images. A simple request accepts no `title`, `assignee`, `draft`, or `finalize` metadata. The server creates an AI-owned Todo task, wraps the original text in `## 元の依頼`, and derives the title from the first non-empty line (up to 100 Unicode characters). It validates and stages the task and its images under the project lock, then publishes them together by renaming the completed task directory. Every accepted submission creates a new task and returns `201 {"task": …}`; the server does not compare content to detect duplicates. A task created with its own metadata continues to use `POST /tasks` or the regular multipart metadata; it does not become a simple request.

### Paging list endpoints

A list endpoint that returns its results in parts chooses the paging style by how the screen shows them.

| Screen | Style | Request and response |
| --- | --- | --- |
| Moves by page (page numbers, a "next page" button) | Offset | A start position and a count in, the rows of that range out. |
| Infinite scroll that keeps appending rows | Cursor (keyset) | An opaque `cursor` in, a `nextCursor` out. |

The archive list is an infinite scroll, on the PC and in the phone sheet, so it uses a cursor. See [Archive pages](#archive-pages) for why a keyset suits appending. No endpoint uses offset paging yet.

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
| 403 | A guard failed, or `ai_only` (a person tried to withdraw a question). |
| 404 | Project, task, epic, or message not found, or a docs file not found. |
| 409 | `question_answered`, `question_withdrawn`, `message_closed`, `request_accepted`, `answer_accepted`, `question_open`, `request_withdrawn`, `task_status_changed`, `planned_version_changed`, `task_not_draft`, `invalid_state_for_draft`, `task_in_backlog`, `send_with_open_questions`, `task_is_draft`, `epic_is_draft`, `epic_in_use`, `epic_id_taken`, `task_not_archived`, `archive_targets_changed`. |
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

The write passes the write guard, and a body with an unknown field, a missing `outcome`, or any other value is refused with `invalid_value` (422). Both routes are on the board router, so the ngrok entrance serves them behind its session like the other board routes. The guide itself runs in the web UI; the server stores only this status. See [saving and recovery](../concepts/saving-and-recovery.md#the-first-run-guides-state).
