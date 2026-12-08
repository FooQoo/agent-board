`orchestrate run-epic` starts the epic's run; `orchestrate run --force` runs the card alone when the user explicitly asked for it. | n/a | 409 |# Error codes

Every failure has a stable machine-readable `code`, a one-line `message`, and a `reason` that says what to do. The CLI prints them (with `--json`, as `{"error": {...}}`) and exits with a code; the web API returns them with an HTTP status. The codes are defined in `src/error.rs`.

The `reason` is written in English, the language agents read. When the board's saved language is Japanese, the web API answers the board page with the `reason` in Japanese. The `code` and the `message` do not change, and the `agboard` command and an orchestrator always get English. A reason that holds the output of another program, such as git or a provider, keeps that output as it is. The sentences are listed in `src/server/refusal_text/`.

For causes and fixes of the common ones, see [Troubleshooting](../troubleshooting.md).

## The failure body

Every failure the server answers, and every failure the CLI prints with `--json`, has one shape:

```json
{"error": {"code": "task_not_found", "message": "task #42 not found.", "reason": "No task has ID 42. Run \"agboard ls\" to see the tasks."}}
```

The three fields are always there and always strings. A few answers add fields of their own next to `error`, never inside it: `currentStatus` with `task_status_changed`, `currentPlannedVersion` with `planned_version_changed`, `questionAnswered`, `questionWithdrawn`, and `questions` with `question_answered` and `question_withdrawn`, and `blockedBy` with `blocked_by_order`, and `epicId` with `epic_run_required`. A page shows the `reason`.

One builder makes the body: `CliError::body` (`src/error/body.rs`) for the CLI, and `src/server/response.rs` on top of it for the server. The server takes the HTTP status from the error with `status_of`, so the same error gets the same status on every route. A failure of the run store (`RuntimeError`) becomes a `CliError` through one conversion (`src/system/store/cli_error.rs`) before it is answered.

The statuses and the codes that use them:

- 400: `invalid_request`, `note_target_closed`, `docs_path_invalid`, `invalid_sections`, and malformed JSON
- 401: `session_required` (the phone entrance)
- 403: `forbidden`, `page_out_of_date`, `human_only`, `ai_only`, `not_connected`, `not_assignee`, `orchestrator_refused`, `return_refused`
- 404: `not_found` and the other `*_not_found` codes
- 405: `method_not_allowed` (the phone entrance)
- 409: `conflict` and the other refusals of the current state
- 413: `docs_too_large`, `payload_too_large`, and a body over 1 MiB
- 415: `docs_not_markdown`, `docs_asset_type`
- 422: Input that breaks a rule: `invalid_argument`, `invalid_value`, `file_invalid`, and the others marked 422 below
- 429: `unlock_locked` (the phone entrance)
- 500: `internal_error`, `database_error`, and the other failures inside the server
- 501: `docs_not_implemented`
- 503: `database_busy`

The tables below give the status of each code.

## Tasks and states

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `task_not_found` | The task ID does not exist in the project. | 3 | 404 |
| `task_archived` | A write targets an archived task. | 1 | 409 |
| `task_not_archived` | A delete or restore targets a task that is not archived. | 1 | 409 |
| `result_plan_not_found` | `result add --plan` (or the API's `plan`) names a plan ID the task does not have: an unknown ID, or the ID of another task's plan. Nothing is written. | 3 | 404 |
| `result_plan_delivered` | `result add --plan` names a plan that a saved result already delivers, and the delivery is not a repeat of that result. Nothing is written; the message names the delivering result's version. | 1 | 409 |
| `final_result_held` | `result add --final` (or the API's `final`, or a final plan) on an AI card in Todo or Doing that has acceptance conditions not met. Nothing is saved as a result: the board keeps the final result as a held record, files a question to the person with three choices (`remove`, `continue`, `stop`), and the message and `reason` name the unmet conditions and the question (`Q-n`). Wait for the answer with `agboard message wait Q-n`, or meet the conditions and record the final result again. A retry while the question is open returns the same error and files no second question. | 1 | 409 |
| `task_is_draft` | An AI `edit`, `history add`, `mv`, or `state` targets a person's draft (`human`); or a person's `mv` to Todo, `epic send`, or send from the board targets one. The `reason` says to wait for the user to finalize it. | 1 | 409 |
| `no_release_version` | `add`, `edit`, `ls`, or `progress` with `--release-version` runs in a project that has no release version. Nothing is saved. Set one with `version release VERSION`, or name a version. The board API answers 422. | 1 | 422 |
| `task_in_backlog` | An agent's `mv` or `state` targets a Backlog task. `mv` to Doing or Done is refused for an agent; it leaves the Backlog only by a send to Todo. | 1 | 409 |
| `send_with_open_questions` | A person's `mv <id> todo`, `epic send`, or Web move to Todo targets a plan with open questions and no confirmation (`--force`, or `ack: true` in the API). Nothing is saved; the message lists the question IDs. After a confirmed send the question stays and the task is Awaiting answer until it is answered. | 1 | 409 |
| `epic_is_draft` | A CLI `epic edit`, or `epic edit --waves`, targets a person's draft epic; or a person sends an epic in a person's draft. | 1 | 409 |
| `human_only` | An agent withdraws a request, confirms a send with open questions (`--force`), runs `mv ... backlog`, or moves a task from Doing back to Todo ("moving a task from Doing back to Todo is for a person only."). Only a person can. | 1 | 403 |
| `not_connected` | The session has no connection to an agent: the board did not start it, or its connection ended. Starting or changing an AI task from Doing onward needs one. | 1 | 403 |
| `not_assignee` | The task belongs to another agent or to a person. | 1 | 403 |
| `agent_in_use` | The agent still has a Doing task, a card the board runs and shows Running, or an active connection, so it cannot be deleted. | 1 | 409 |
| `no_agent_for_role` | No live agent has the role that the work needs: "No agent has the planning role." or "No agent has the execution role." Give an agent that role in settings. | 1 | 409 |
| `agent_not_found` | No live agent has this ID. | 1 | 404 |
| `agent_name_taken` | Another live agent of the project has this name. | 1 | 409 |
| `task_not_draft` | A web edit targets a task that is not a draft. | 1 | 409 |
| `note_target_closed` | A request names a card as its target, and the card is Done or archived. | 2 | 400 |
| `task_is_done` | An AI change targets a Done task. Two changes are allowed: the first `result add --final` on a Done task with no final result, and a publication record (`result add --published`). | 1 | 409 |
| `acceptance_required` | An AI card with no acceptance condition is sent to Todo (`mv <id> todo`, `epic send`, a board send), is moved to Doing, or is created straight in Todo (`add` without `--backlog`, the board's create, a simple request). Nothing is saved; the `reason` says to add at least one condition. A person's card needs none, and a card in the Backlog can be saved and edited without one. | 1 | 409 |
| `acceptance_unmet` | An AI moves a task to Done while a condition is unmet or the frontmatter is invalid. | 2 | n/a |
| `invalid_state_for_column` | The run state is not valid in that lane (for example Running in Todo). | 1 | 422 |
| `invalid_state_change` | A run-state change that is not allowed. In Doing only Idle to Running, Running to Paused, and Paused to Running are allowed (for example Running to Idle and Idle to Paused are refused). A value other than `idle`, `running`, or `paused`, such as `ran` or `awaiting_answer`, is refused as `invalid_value`. | 2 | 422 |
| `invalid_state_for_assignee` | A human task is given a run state other than Idle. | 2 | 422 |
| `invalid_state_for_draft` | A running task is made a draft. | 1 | 409 |
| `archive_targets_changed` | A bulk archive target moved or was deleted since the confirmation opened. | 1 | 409 |
| `task_document_changed` | The task document changed after the person reviewed it. Nothing is confirmed; read the current document and confirm again. | 1 | 409 |

## Questions and answers

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `questions_unanswered` | An agent tried to set a task to Running, or to move it to Done, while the task waits for a person. | 1 | 409 |
| `question_answered` | An answer names a question that already has a reply. Nothing is saved; the output includes the recorded questions. | 1 | 409 |
| `question_withdrawn` | An answer names a question that was withdrawn. Nothing is saved. | 1 | 409 |
| `start_blocked_by_questions` | Kept for compatibility. Sending no longer returns it; a plan with open questions gives `send_with_open_questions` instead. | 1 | 409 |
| `message_not_found` | The question or request ID does not exist in the project. | 3 | 404 |
| `message_closed` | A withdrawal names a question that already has a reply, or a request that was already accepted. | 1 | 409 |
| `message_still_open` | A message is set aside while it still waits: a question with no answer, or a request no agent accepted. | 1 | 409 |
| `message_type_mismatch` | A command or request for one kind names the other: for example, `answer` with a request ID. | 2 | 422 |
| `request_accepted` | An acceptance names a request that was already accepted. | 1 | 409 |
| `answer_accepted` | An acceptance names a question whose answer an agent already took in. | 1 | 409 |
| `question_open` | An acceptance names a question that has no answer yet. | 1 | 409 |
| `request_withdrawn` | An acceptance or a second withdrawal names a request that was withdrawn. An acceptance of a withdrawn question is `question_withdrawn`. | 1 | 409 |
| `ai_only` | A person withdraws a question, asks one, or accepts a request or an answer. Only an agent can do these. | 1 | 403 |
| `orchestrator_refused` | `orchestrate request` was turned away without asking the user. The `reason` says why: the session was started by the board (it works as its card's agent and cannot become an orchestrator), the command did not run inside a Claude Code or Codex session, or an earlier request is still open (wait for the answer or for its 10 minutes to pass). See [Orchestrator connection](../concepts/agents.md#orchestrator-connection). | 1 | 403 |
| `return_refused` | `result return` to a card the chat may not write did not write the report. The `reason` says why: the command did not run inside a Claude Code or Codex chat (`no_session`), it runs in a session the board started (`board_session`), three approval requests already wait (`too_many_requests`), the user has not approved this report (`not_approved`), the approval is more than 10 minutes old (`expired`), or it was for another card or other words (`changed`). Nothing is written. See [Approving one report to a protected card](../concepts/agents.md#report-approval). | 1 | 403 |
| `choice_unknown` | The answer names a choice that is not in the question. | 2 | 422 |
| `content_language_mismatch` | The board has a saved language (`ja` or `en`), and a line of the new text an agent wrote (`--actor ai`, `history add`, `message ask`, `epic edit`, `edit`) is in the other language. Nothing is written; the reason names the saved language and the offending line. The agent rewrites the new text in that language, keeping quotes, names, code, and identifiers, and runs the command again. Only new or changed lines are checked, and the web API and `--actor human` are not. See [Agents](../concepts/agents.md#language-of-agent-text). | 2 | 422 |
| `task_status_changed` | A move named the status it started from (`fromStatus`), and the task is no longer in it. Nothing is written; the body adds `currentStatus`. | 1 | 409 |
| `card_running` | A change of a card's agent named a card the board runs and shows Running (the derived state, `TaskView::effective_state`). Nothing is written; stop the run, then change the agent. A card the board does not run is judged by its stored state and goes back to waiting instead. `epic assign` reports the card as skipped with this code. | 1 | 409 |
| `epic_card_running` | A change of a card's agent would change every open card of its epic, and one of them is running: the board runs it and shows Running, or a session reported Running. Nothing is written; the message names the running card. | 1 | 409 |
| `planned_version_changed` | A planned-version change named the version the page showed (`expectedPlannedVersion`), and the task has another one now. Nothing is written; the body adds `currentPlannedVersion`. | 1 | 409 |

## Runs

These come from the routes that start, stop, and read runs (a card's, an epic's, and a request's planning run) and from the worktree routes. Their `message` is fixed, and their `reason` says what happened in words a person can act on, for example "This task is already running.".

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `conflict` | The board refused a start, a stop, or a change in the current state: the card is already running, a run did not leave after it was interrupted, a worktree holds unsaved work, and so on. | 1 | 409 |
| `blocked_by_order` | A card run was started before the cards that come first in its epic. The body adds `blockedBy`, the number of the card it waits for. | n/a | 409 |
| `epic_run_required` | The board page or an orchestrator started a card of a planned epic alone; its cards run in the epic's run. The body adds `epicId`. `orchestrate run --force` runs the card alone when the user explicitly asked for it. | n/a | 409 |
| `invalid_request` | The run store refused the request as malformed, or `Last-Event-ID` is not an event number. | 1 | 400 |
| `not_found` | The run store has no such record, such as an epic that has not run or a run that does not belong to the card. | 1 | 404 |
| `internal_error` | The server failed inside while handling the request. | 1 | 500 |

A refused run that no agent can take answers `no_agent_for_role` (409), the same code as the CLI.

## Projects, epics, and attachments

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `project_not_found` | No project matches the name or ID. | 4 | 404 |
| `project_name_exists` | A project with the same name exists. | 2 | 409 |
| `folder_unbound` | The working folder is not bound to a project. | 4 | n/a |
| `bound_project_missing` | The project bound to the folder no longer exists. | 4 | n/a |
| `folder_bound_elsewhere` | The folder already belongs to another project. | 2 | n/a |
| `epic_not_found` | The EPIC-ID does not exist. | 1 | 404 |
| `epic_id_taken` | An epic with the same EPIC-ID exists. | 1 | 409 |
| `epic_in_use` | A task still refers to the epic. | 1 | 409 |
| `epic_open_ended` | The epic is `BUG` or `ENHANCEMENT`, which are kept for sorting bug reports and improvements and cannot be deleted. Their names and colors can still change. | 1 | 409 |
| `attachment_not_found` | The image ID does not exist. | 1 | 404 |
| `attachment_limit_exceeded` | An image is too large, or the owner has too many images. | 1 | 422 |

## Input and files

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `invalid_argument` | A command argument is missing or malformed; for example, `message answer` with both `--text` and `--text-file`, or a text option such as `--reason` whose next word is a flag or starts with `-` (the message then suggests the `--reason="..."` form or a file). | 2 | 422 |
| `invalid_value` | A value breaks a rule (length, format, and so on). | 2 | 422 |
| `confirmation_required` | A deletion needs a human y/N in a terminal. | 1 | n/a |
| `file_invalid` | A shared file is malformed or breaks the format. | 1 | 422 |
| `format_unsupported` | A shared file has an unsupported `formatVersion`. A `task.json` must be version 3, and an earlier task file is rejected without conversion; other shared files accept version 1 or 2 (the message says "Only formatVersion 2 is supported"). | 1 | 500 |
| `file_unreadable` | A shared file cannot be read. | 1 | 500 |
| `file_error` | A shared file cannot be written, or a journal cannot be recovered. | 1 | 500 |
| `database_busy` | The project write lock was not free within 5 seconds. | 1 | 503 |
| `database_error` | An unexpected failure while reading or writing. | 1 | 500 |

## Server and waiting

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `already_serving` | Another `serve` already runs on this data area. When it was started automatically, the reason says to run `agboard serve -d` to keep it. | 1 | n/a |
| `port_in_use` | The port given to `serve` is taken. The reason names what holds it: another Agent Board server with a different data area (with its pid), or another program. An automatic server takes another port instead. | 1 | n/a |
| `local_network_denied` | The OS or a sandbox refused to let `agboard` listen on or connect to `127.0.0.1` (`EACCES` or `EPERM`). In Codex, `agboard setup` allows `agboard` to run outside the sandbox. | 1 | n/a |
| `board_unavailable` | A waiting `message ask`, `message wait`, `open`, or the hook cannot reach the server: autostart is off (`AGBOARD_AUTOSTART=0`), the server could not start (the reason names `serve.log`), the server named in `serve.json` does not answer, or the connection failed. A waiting `message ask` checks the server before saving, so an unavailable server leaves no question; `--no-wait` needs no server. | 1 | n/a |
| `remote_unavailable` | `show remote` with `--project` has no ready ngrok connection to report: no server is running, or the connection is not `ready` (disabled, starting, reconnecting, failed, and so on). The reason says which; when the connection failed, it names the failure code. Nothing is started, and no address or passcode is printed. | 1 | n/a |
| `invalid_domain` | `setup remote --domain` is not a bare host name: it has a scheme, a path, a port, a wildcard, or spaces. The board's settings API returns the same code with HTTP 422. Nothing is saved. | 2 | 422 |
| `keychain_unavailable` | `setup remote --token-stdin` (or the token question of `setup`) cannot use the OS keychain. Nothing is saved, including the other options of the same command. The board's API returns the same code with HTTP 409. | 1 | 409 |
| `browser_open_failed` | `open` could not start the program that opens the browser (`open`, `xdg-open`, or `AGBOARD_BROWSER_OPENER`). The reason names the address to open by hand. A browser that may not be opened (`AGBOARD_OPEN_BROWSER=0`, SSH, no display) is not an error. | 1 | n/a |
| `project_has_no_folder` | The project has no bound folder that still exists, so the board cannot work there. Bind one with `agboard project bind`. | 1 | 409 |
| `spec_feature_invalid` | `spec scope --feature` named an ID that is not upper-case letters, digits, and underscores starting with a letter. Nothing is read. | 2 | n/a |
| `spec_entry_required` | `spec scope` has nothing to read: a feature outside the Feature Catalog was given without `--entry`, or a catalog feature has no `code_refs` and no `--entry`. | 2 | n/a |
| `spec_entry_not_found` | None of the entries of `spec scope` exists at the commit as an included file or folder (a manual feature fails on any missing entry). The reason names each entry and says whether it was not found or holds only excluded files. | 1 | n/a |
| `spec_commit_not_found` | `spec scope --commit` does not name a commit of the repository, or starts with `-`. | 1 | n/a |
| `spec_not_a_repository` | The folder `spec scope` reads is not inside a git repository. | 1 | n/a |
| `spec_folder_not_bound` | `spec scope --folder` is not a bound folder of the project, or does not exist. | 1 | n/a |
| `spec_git_failed` | A git command of `spec scope`, `spec read`, `spec check`, `spec save`, or `spec diff` could not start or did not finish within its time limit. | 1 | n/a |
| `spec_path_excluded` | `spec read` named a file the scope rules exclude (or a folder whose tracked files are all excluded). The message names the path and the exclusion reason. Nothing is printed. | 1 | n/a |
| `spec_path_not_found` | `spec read` named a file or folder that is not tracked at the commit. A file that exists only in the working tree, or was added after the commit, is not found. | 1 | n/a |
| `spec_lines_out_of_range` | `spec read` asked for lines past the end of a file. The message gives the number of lines in the file. | 1 | n/a |
| `spec_read_too_large` | `spec read` would print more than 100 files or more than 1 MiB of content. Narrow the targets. | 1 | n/a |
| `spec_draft_invalid` | `spec check` or `spec save` cannot check the draft: it cannot be read, is not UTF-8, is over 2 MiB, has an unclosed front matter, or gives no commit (neither `--commit` nor `source_commit`). `spec save` also refuses a draft whose front matter is not `kind: feature` with the `id` of `--feature`. `spec diff` returns it when the front matter of the saved spec is never closed. | 2 | n/a |
| `spec_draft_unchecked` | `spec save` was given a draft in which `spec check` finds problems. Nothing is written. | 1 | n/a |
| `spec_save_conflict` | `spec save` found the spec file edited, created, or removed since the revision given with `--base`, or a folder on the way to it that is a link or a file. Nothing is written, and the spec file stays as it is. | 1 | n/a |
| `cursor_invalid` | The cursor is malformed or belongs to another project. | 1 | n/a |
| `hook_cwd_unavailable` | The hook's input `cwd` is an absolute path that does not exist or cannot be read. It is reported as `AGBOARD_ERROR`; a folder that cannot be checked is never treated as unbound. | n/a (hook output) | n/a |
| `invalid_hook_input` | The hook input is not valid JSON, is too large, or has a `cwd` that is not a string or not an absolute path. Reported as `AGBOARD_ERROR`. | n/a (hook output) | n/a |
| `forbidden` | A web write failed the guard (Host, Origin, `Sec-Fetch-Site`, or token). | n/a | 403 |
| `invalid_sections` | The `sections` query of a Detail route is not `document`, `history`, or `document,history`. See [Web API](./web-api.md#summary-and-detail). | n/a | 400 |
| `not_implemented` | The Summary or Detail route exists but its handler is not written yet. | n/a | 501 |

## Remote connection

These are returned by the `/api/monitor-connections` routes (see [Web API](./web-api.md#remote-connection)) and carry no secret value.

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `revision_conflict` | The settings changed since the page read them. | n/a | 409 |
| `save_failed` | The settings could not be saved. Nothing changed and nothing started. | n/a | 500 |
| `token_required` | A start found no token in the request, the environment, or the secure storage. | n/a | 422 |
| `keychain_unavailable` | Saving or deleting the token was asked for but the PC's secure storage cannot do it. Nothing was saved or changed. | n/a | 409 |
| `settings_unreadable` | A start while the saved settings file cannot be read. Save the settings again first. | n/a | 409 |
| `start_failed` | The connection could not be started for an internal reason. | n/a | 500 |
| `device_not_found` | The device id to unregister is not registered (for example it was removed already). | n/a | 404 |
| `invalid_domain` | The domain in the settings is not a bare host name (a scheme, path, port, or wildcard was given). Nothing was saved. | n/a | 422 |
| `invalid_provider` | The provider in the settings is not `ngrok` or `tailscale`. Nothing was saved. | n/a | 422 |
| `invalid_value` | The token or the body breaks a rule (for example `save` without a token, or an unknown field). | n/a | 422 |

On the command line, `serve --monitor ngrok` with a missing or invalid option exits 2 with `invalid_argument`; a connection that cannot start exits 1. The failure codes in the state object (`failure`) are listed in [Web API](./web-api.md#remote-connection).

On the ngrok entrance, a request that fails the Host check gets a 403 `forbidden` with the reason `not available`, a missing or expired session gets 401 `session_required`, and a write without the public Origin, same-origin metadata, or CSRF token gets 403 `forbidden`. `POST /api/remote/unlock` answers a wrong passcode with 403 `unlock_failed` and, after five wrong ones in a row, every attempt with 429 `unlock_locked`; neither says how many tries are left. The push routes answer 409 `device_required` when the session has no registered device, and 400 `invalid_subscription` when the endpoint is not a public `https` address or the keys are not valid.

## Project docs

These are returned by the `/api/projects/{projectId}/docs/…` routes (see [Web API](./web-api.md#project-docs)). They are not CLI errors, so they have no exit code.

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `docs_path_invalid` | The path is empty, absolute, too long (1,024 bytes, or 255 bytes in one part), nested more than 17 parts deep, or has an empty part, a part that starts with a dot (such as `..`), a backslash, or a control character; or a file or folder on the way is a symbolic link. The `reason` says which. | n/a | 400 |
| `docs_not_found` | No such file under `docs/`, or the path names a folder. | n/a | 404 |
| `docs_not_markdown` | The file routes were given a name that does not end in `.md` or `.mdx`. | n/a | 415 |
| `docs_asset_type` | The image route was given a file that is not PNG, JPEG, WebP, GIF, AVIF, or SVG. | n/a | 415 |
| `docs_not_implemented` | A Docs operation that is not available yet. No route returns it now; it stays in the error list. | 1 | 501 |
| `docs_open_failed` | The open route could not open `docs/` or the file: the folder does not exist, or the program could not be started. The `reason` says which. | n/a | 500 |
| `release_doc_refused` | `release doc` did not write the release document: its `agboard:generated` marker lines are not exactly one start line followed by one end line, the path is not a regular file, or the file changed while it was generated. The file is left as it was. Fix the markers or run the command again. | 1 | 409 |
| `docs_too_large` | A file over 2 MiB, or an image over 10 MiB. | n/a | 413 |
| `docs_not_utf8` | The file is not valid UTF-8 text. It is not changed. | n/a | 422 |

## Display preferences

These are returned by the `/api/preferences` route (see [Web API](./web-api.md#display-preferences)). They are not CLI errors, so they have no exit code. A preferences file that cannot be read is not an error: the defaults are used.

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `invalid_preferences` | The body has an unknown field, a value that is not allowed, or neither `locale` nor `theme`. Nothing is saved. | n/a | 422 |
| `preferences_unavailable` | The preferences file could not be written. The saved value is unchanged. | n/a | 500 |


## Project mode

These are returned by the `/api/projects/{projectId}/mode` route (see [Web API](./web-api.md#project-mode)). They are not CLI errors, so they have no exit code. A modes file that cannot be read is not an error: the project reads as sparring.

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `invalid_mode` | The body is not exactly one of `{"mode": "sparring" \| "sleep" \| "auto"}` or a `{"schedule": {enabled, start, end}}` with two different `HH:MM` times. Nothing is saved. | n/a | 422 |
| `mode_unavailable` | The modes file could not be written. The saved mode is unchanged. | n/a | 500 |

## Phone notification settings

These are returned by the `/api/notification-settings` route (see [Web API](./web-api.md#phone-notification-settings)). They are not CLI errors, so they have no exit code. A settings file that cannot be read is not an error: the defaults are used.

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `invalid_notification_settings` | The body is empty, has neither a `kinds` nor a `summary` group, or has an unknown or missing field, or `summary.intervalMinutes` is not 0, 30, 60, 120, or 240. Nothing is saved. | n/a | 422 |
| `notification_settings_unavailable` | The settings file could not be written. The saved value is unchanged. | n/a | 500 |

## Exit codes

| Exit | Meaning |
| --- | --- |
| 0 | Success. |
| 1 | The operation is not allowed in the current state, or something failed. |
| 2 | The input is wrong. |
| 3 | The task, question, or request was not found. |
| 4 | The project was not found or the folder is not bound. |
| 5 | `message ask` or `message wait` reached its `--timeout` before every question was answered. The questions stay open. |
| 6 | Every question that `message ask` or `message wait` was still waiting on was withdrawn. |
| 7 | `orchestrate request` was denied by the user. Exits 5 and 6 mean the same as for `message ask`: the request timed out or expired (5), or was withdrawn (6). |

Other web statuses: 400 for malformed JSON and 413 for a body over 1 MiB. Guards run before the target is looked up, so a refused request never reveals what exists.

`setup` and `update` print their own report and use their own codes: 0 for success, nothing to do, or a cancel; 1 when an agent failed, or when `setup` could set up no agent; 2 for a bad command line, or for no terminal (or `--json`) without the needed `--agent`, `--yes`, or `--dry-run`. With the global `--json`, the report is JSON with each agent's `status` and `reason`. An agent's failure reason is a sentence, for example `The codex command was not found on PATH`, and the reason of a skipped agent uses the same field. A hook that finds no binding for a readable folder is not an error: it prints nothing and exits 0. See [Setup and update](../concepts/agents.md#setup-and-update).
