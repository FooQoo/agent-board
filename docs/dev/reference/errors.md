# Error codes

Every failure has a stable machine-readable `code`, a one-line `message`, and a `reason` that says what to do. The CLI prints them (with `--json`, as `{"error": {...}}`) and exits with a code; the web API returns them with an HTTP status. The codes are defined in `src/error.rs`.

The `reason` is written in English, the language agents read. When the board's saved language is Japanese, the web API answers the board page with the `reason` in Japanese. The `code` and the `message` do not change, and the `agboard` command always gets English. A reason that holds the output of another program, such as git, keeps that output as it is. The sentences are listed in `src/server/refusal_text/`.

For causes and fixes of the common ones, see [Troubleshooting](../troubleshooting.md).

## The failure body

Every failure the server answers, and every failure the CLI prints with `--json`, has one shape:

```json
{"error": {"code": "task_not_found", "message": "task #42 not found.", "reason": "No task has ID 42. Run \"agboard ls\" to see the tasks."}}
```

The three fields are always there and always strings. A few answers add fields of their own next to `error`, never inside it: `currentStatus` with `task_status_changed`, and `currentPlannedVersion` with `planned_version_changed`. A page shows the `reason`.

One builder makes the body: `CliError::body` (`src/error/body.rs`) for the CLI, and `src/server/response.rs` on top of it for the server. The server takes the HTTP status from the error with `status_of`, so the same error gets the same status on every route.

`POST /api/lamp/events`, the route the Lamp hook posts to, answers with a status and no body: 204 when every event was usable, 400 when one was not, and 415 or 422 for a body that is not JSON or does not parse.

The statuses and the codes that use them:

- 400: `invalid_json` (a body that is not valid JSON), `docs_path_invalid`, `invalid_sections`, `invalid_subscription` (the phone entrance)
- 401: `session_required` (the phone entrance)
- 403: `forbidden`, `page_out_of_date`, `human_only`, `unlock_failed` (the phone entrance)
- 404: the `*_not_found` codes, and `not_found` (the phone entrance)
- 405: `method_not_allowed` (the phone entrance)
- 409: the refusals of the current state
- 413: `docs_too_large`, `payload_too_large` (a body over its limit, 1 MiB for most routes)
- 415: `unsupported_media_type` (a body not sent as JSON), `docs_not_markdown`, `docs_asset_type`
- 422: Input that breaks a rule: `invalid_argument`, `invalid_value`, `file_invalid`, `invalid_multipart` (a malformed image upload), and the others marked 422 below
- 429: `unlock_locked` (the phone entrance)
- 500: `database_error` and the other failures inside the server
- 501: `docs_not_implemented`
- 503: `database_busy`, and `board_unavailable` while an automatic server is stopping because it was not used

The tables below give the status of each code.

## Tasks and states

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `task_not_found` | The task ID does not exist in the project. | 3 | 404 |
| `task_archived` | A write targets an archived task. | 1 | 409 |
| `task_not_archived` | A delete or restore targets a task that is not archived. | 1 | 409 |
| `result_plan_not_found` | `result add --plan` (or the API's `plan`) names a plan ID the task does not have: an unknown ID, or the ID of another task's plan. Nothing is written. | 3 | 404 |
| `result_plan_delivered` | `result add --plan` names a plan that a saved result already delivers, and the delivery is not a repeat of that result. Nothing is written; the message names the delivering result's version. | 1 | 409 |
| `task_is_draft` | An AI `edit`, `history add`, `mv`, or `state` targets a person's draft (`human`); or a person's `mv` to Todo, `epic send`, or send from the board targets one. The `reason` says to wait for the user to finalize it. | 1 | 409 |
| `no_release_version` | `add`, `edit`, `ls`, or `progress` with `--release-version` runs in a project that has no release version. Nothing is saved. Set one with `version release VERSION`, or name a version. The board API answers 422. | 1 | 422 |
| `task_in_backlog` | An agent's `mv` or `state` targets a Backlog task. `mv` to Doing or Done is refused for an agent; it leaves the Backlog only by a send to Todo. | 1 | 409 |
| `epic_is_draft` | A CLI `epic edit`, or `epic edit --waves`, targets a person's draft epic; or a person sends an epic in a person's draft. | 1 | 409 |
| `human_only` | An agent uses `mv --force`, runs `mv ... backlog`, or moves a task from Doing back to Todo ("moving a task from Doing back to Todo is for a person only."). Only a person can. | 1 | 403 |
| `task_not_draft` | A web edit targets a task that is not a draft. | 1 | 409 |
| `task_is_done` | An AI change targets a Done task. Two changes are allowed: the first `result add --final` on a Done task with no final result, and a publication record (`result add --published`). | 1 | 409 |
| `acceptance_required` | An AI card with no acceptance condition is sent to Todo (`mv <id> todo`, `epic send`, a board send), is moved to Doing, or is created straight in Todo (`add` without `--backlog`, an `add --batch` task without `"backlog": true`, the board's create, a simple request). Nothing is saved; the `reason` says to add at least one condition. A person's card needs none, and a card in the Backlog can be saved and edited without one. | 1 | 409 |
| `acceptance_unmet` | An AI moves a task to Done while a condition is unmet or the frontmatter is invalid, or records a final result (`result add --final`) on an AI card in Todo or Doing whose conditions are not all met. Nothing is recorded; meet the conditions, or settle them with the user, and run the command again. | 2 | n/a |
| `invalid_state_change` | A run-state change that is not allowed. In Doing only Idle to Running, Running to Paused, and Paused to Running are allowed (for example Running to Idle and Idle to Paused are refused). A value other than `idle`, `running`, or `paused`, such as `ran`, is refused as `invalid_value`. | 2 | 422 |
| `invalid_state_for_assignee` | A run state other than Idle is given to a human task, or to an AI task outside Doing. | 2 | 422 |
| `invalid_state_for_draft` | A running task is made a draft. | 1 | 409 |
| `archive_targets_changed` | A bulk archive target moved or was deleted since the confirmation opened. | 1 | 409 |
| `task_document_changed` | The task document changed after the person reviewed it. Nothing is confirmed; read the current document and confirm again. | 1 | 409 |

## Concurrent changes and language

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `content_language_mismatch` | The board has a saved language (`ja` or `en`), and a line of the new text an agent wrote (`--actor ai`: `add`, `add --batch`, `edit`, `history add`, `inventory`, `epic edit`, `result add`, and the reasons of `mv` and `state`) is in the other language. Nothing is written; the reason names the saved language and the offending line. The agent rewrites the new text in that language, keeping quotes, names, code, and identifiers, and runs the command again. Only new or changed lines are checked, and the web API and `--actor human` are not. See [Agents](../concepts/agents.md#language-of-agent-text). | 2 | 422 |
| `task_status_changed` | A move named the status it started from (`fromStatus`), and the task is no longer in it. Nothing is written; the body adds `currentStatus`. | 1 | 409 |
| `planned_version_changed` | A planned-version change named the version the page showed (`expectedPlannedVersion`), and the task has another one now. Nothing is written; the body adds `currentPlannedVersion`. | 1 | 409 |

## Many tasks in one call

`add --batch` and `inventory` check the whole file before they write anything. A file that cannot be read, is not JSON, is not a list (or `{"tasks": [...]}` / `{"items": [...]}`), or is empty is refused as `invalid_value` (exit 2) with nothing written. `inventory` also refuses an ID that is not in the project as `task_not_found` (exit 3) before it writes.

The items are then applied in order. When one is refused, the command stops there. `add --batch` returns the refusal of the first task as it is; for a later task it returns `invalid_value` whose reason names the refused task, why it was refused, and the tasks created before it. `inventory` always returns `invalid_value` that names the refused ID, why it was refused, and the IDs fully applied before it. See [Planned tasks and inventory](../../guide/delegate/inventory.md).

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
| `message_not_found` | A dismissal names a periodic summary that does not exist in the project. | n/a | 404 |

## Input and files

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `invalid_argument` | A command argument is missing or malformed; for example, both `--reason` and `--reason-file`, or a text option such as `--reason` whose next word is a flag or starts with `-` (the message then suggests the `--reason="..."` form or a file). | 2 | 422 |
| `invalid_value` | A value breaks a rule (length, format, and so on). | 2 | 422 |
| `confirmation_required` | A deletion needs a human y/N in a terminal. | 1 | n/a |
| `file_invalid` | A shared file is malformed or breaks the format. | 1 | 422 |
| `format_unsupported` | A shared file has an unsupported `formatVersion`. A task's record must be version 3, and an earlier one is rejected without conversion; other shared files accept version 1 or 2 (the message says "Only formatVersion 2 is supported"). | 1 | 500 |
| `file_unreadable` | A shared file cannot be read. | 1 | 500 |
| `file_error` | A shared file cannot be written, or a pending file write cannot be applied. | 1 | 500 |
| `database_busy` | The project write lock was not free within 5 seconds. | 1 | 503 |
| `database_error` | An unexpected failure while reading or writing. | 1 | 500 |

## Server, hooks, and specs

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `already_serving` | Another `serve` already runs on this data area. When it was started automatically, the reason says to run `agboard serve -d` to keep it. | 1 | n/a |
| `port_in_use` | The port given to `serve` is taken. The reason names what holds it: another Agent Board server with a different data area (with its pid), or another program. An automatic server takes another port instead. | 1 | n/a |
| `local_network_denied` | The OS or a sandbox refused to let `agboard` listen on or connect to `127.0.0.1` (`EACCES` or `EPERM`). In Codex, `agboard setup` allows `agboard` to run outside the sandbox. | 1 | n/a |
| `board_unavailable` | `open`, `stop`, or an automatic start cannot reach the server: autostart is off (`AGBOARD_AUTOSTART=0`), the server could not start (the reason names `serve.log`), the server named in `serve.json` does not answer, or the connection failed. The server itself answers it with HTTP 503 while an automatic server is stopping because it was not used. | 1 | 503 |
| `remote_unavailable` | `show remote` with `--project` has no ready Tailscale connection to report: no server is running, or the connection is not `ready` (disabled, starting, failed, and so on). The reason says which; when the connection failed, it names the failure code. Nothing is started, and no address or passcode is printed. | 1 | n/a |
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
| `hook_cwd_unavailable` | The hook's input `cwd` is an absolute path that does not exist or cannot be read. It is reported as `AGBOARD_ERROR`; a folder that cannot be checked is never treated as unbound. | n/a (hook output) | n/a |
| `invalid_hook_input` | The hook input is not valid JSON, is too large, or has a `cwd` that is not a string or not an absolute path. Reported as `AGBOARD_ERROR`. | n/a (hook output) | n/a |
| `forbidden` | A web write failed the guard (Host, Origin, `Sec-Fetch-Site`, or token). | n/a | 403 |
| `page_out_of_date` | A write came from a board page older than the running server. Reload the page. | n/a | 403 |
| `invalid_sections` | The `sections` query of a Detail route is not `document`, `history`, or `document,history`. See [Web API](./web-api.md#summary-and-detail). | n/a | 400 |

## Remote connection

These are returned by the `/api/monitor-connections` routes (see [Web API](./web-api.md#remote-connection)) and carry no secret value.

| Code | When | Exit | HTTP |
| --- | --- | --- | --- |
| `revision_conflict` | The settings changed since the page read them. | n/a | 409 |
| `save_failed` | The settings or the device list could not be saved. Nothing changed and nothing started. | n/a | 500 |
| `settings_unreadable` | A start while the saved settings file cannot be read. Save the settings again first. | n/a | 409 |
| `start_failed` | The connection could not be started for an internal reason. | n/a | 500 |
| `device_not_found` | The device id to unregister is not registered (for example it was removed already). | n/a | 404 |
| `invalid_value` | The body is too large or malformed (for example an unknown field). Nothing was saved. | n/a | 422 |

On the command line, `serve --monitor` with a value other than `tailscale` exits 2; a connection that cannot start exits 1. The failure codes in the state object (`failure`) are listed in [Web API](./web-api.md#remote-connection).

On the remote (Tailscale) entrance, a request that fails the Host check gets a 403 `forbidden` with the reason `not available`, a missing or expired session gets 401 `session_required`, and a write without the entrance's Origin, same-origin metadata, or CSRF token gets 403 `forbidden`. `POST /api/remote/unlock` answers a wrong passcode with 403 `unlock_failed` and, after five wrong ones in a row, every attempt with 429 `unlock_locked`; neither says how many tries are left. The push routes answer 409 `device_required` when the session has no registered device, and 400 `invalid_subscription` when the endpoint is not a public `https` address or the keys are not valid.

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
| 3 | The task was not found. |
| 4 | The project was not found or the folder is not bound. |

Other web statuses: 400 for malformed JSON and 413 for a body over its limit. Guards run before the target is looked up, so a refused request never reveals what exists.

`setup` and `update` print their own report and use their own codes: 0 for success, nothing to do, or a cancel; 1 when an agent failed, or when `setup` could set up no agent; 2 for a bad command line, or for no terminal (or `--json`) without the needed `--agent`, `--yes`, or `--dry-run`. With the global `--json`, the report is JSON with each agent's `status` and `reason`. An agent's failure reason is a sentence, for example `The codex command was not found on PATH`, and the reason of a skipped agent uses the same field. A hook that finds no binding for a readable folder is not an error: it prints nothing and exits 0. See [Setup and update](../concepts/agents.md#setup-and-update).
