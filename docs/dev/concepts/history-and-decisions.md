# History and acceptance conditions

How Agent Board records what happened (history) and decides when a task is finished (acceptance conditions, planned results, and automatic Done). The board takes no questions: an agent asks the user in its own chat and records what was decided in the history.

## History

History is one timeline of work progress and every task operation. Each entry has exactly two fields, in storage, the API, and the CLI alike:

- `at`: UTC time in exactly `YYYY-MM-DDTHH:MM:SSZ`.
- `reason`: 1 to 10,000 characters, not only whitespace.

Extra fields such as an ID, kind, actor, or transition are rejected.

- Create, lane move, run-state change, draft toggle, epic change, planned version change (the entry records the version before, the version after, and the time), archive, restore, a person checking or unchecking a condition, a recorded result, and automatic Done append history automatically. If a move or a state change omits the reason, the product generates one from the operation and the current state.
- Agents append a decision that changes no state but matters later with `agboard --project NAME history add ID [--reason TEXT | --reason-file PATH]`, or with the `history` field of an item in `agboard inventory`. The product assigns the time and refuses AI appends to drafts, archived tasks, and Done tasks. A blank reason is generated from the current lane and run state.
- `agboard result add` records a result delivered to the requester and appends one entry that names the version and the first line of the summary. A retry of a result that already exists appends nothing. Results themselves are stored in the task's record, not in history; see [Files](../reference/files.md#results).
- History keeps decisions and grounds, not a step log. A decision that changes the lane or run state goes in the `--reason` of `mv` or `state`; the entry the operation appends is the one record. A decision that changes no state but matters later is added once with `history add`, with the grounds, the decision, and when known the condition for reconsidering. Example: "The public wording depends on the result of checking on a real device, so the card stays in Todo until that check is done." An answer the user gave in the chat is recorded the same way. Reading the list needs no entry, `result add` records itself, and verification evidence and results stay in the task body and `result add`.
- The UI shows time and content only, newest first, and draws each reason as Markdown, the same way as a task body. CLI `show` and snapshots return the full history.

Workflow data is never derived from history text, so editing history never changes a lane, a run state, or a result.

### Language of generated text

Generated history and the product's fixed texts use the language saved in the settings (`en` or `ja`, in the `preferences` row of `agboard.db`). Browser, CLI, and background operations such as automatic Done all read the saved row when they write, so a change of the setting applies to the next generated text, whatever the browser, the request, or the task body says. `HistoryLanguage` in `src/business/store/history_language.rs` and `FileStore::explicit_language` resolve it. When no valid setting is saved, a browser operation uses the UI language (`en` or `ja`) sent with that request; without one, including CLI operations and automatic Done, the product infers the language from the latest task body: Japanese characters select Japanese; otherwise it uses English. Empty bodies and the default template use the title. Frontmatter and previous history are excluded from inference. Explicit nonblank reasons are preserved verbatim, and existing history is never translated. Japanese history names lanes and run states as the Japanese screen does (未着手, 進行中, 稼働中, and so on).

Agents must supply an explicit reason and author it in the language saved in the settings, which the progress table gives as `locale`; only when no language is saved do they follow the task body's language. With a language saved, `content_language::ensure` in `src/content_language.rs` checks agent text before it is written: the reasons of `history add`, `mv`, `state`, and `epic send`, the texts of `add`, `edit`, `epic`, `result`, and `inventory`. A text in the other language fails with `content_language_mismatch`. The [agent Skill](./agents.md) defines this workflow.

## Acceptance conditions and automatic Done {#acceptance-conditions-and-automatic-done}

Only `TASK.md` has managed acceptance conditions. They sit in frontmatter together with history:

```markdown
---
acceptance:
  - id: AC-1
    text: List tasks as JSON.
    done: false
history: []
---

(Task plan, verification results, references to artifacts)
```

- `acceptance` is a list; omitted, `null`, and empty all mean zero items. Each item has exactly `id` (`AC-<positive integer>`, no leading zero, unique in the file), `text` (1 to 2,000 characters after trimming), and `done` (boolean). Numbers are never reassigned.
- Other top-level keys are preserved on save (YAML formatting may be normalized). A file without frontmatter, or with old heading-based `- [ ] AC-n.` lines, has zero conditions; old formats are not migrated.
- The body holds the plan, concise verification results, and artifact references. Decisions and operations go only to `history`.

**Automatic Done.** An AI-owned, non-draft, unarchived Todo or Doing task moves to Done by itself when its final result is recorded and every planned result (`resultPlans`) is delivered, that is, a saved result carries each plan's `RP-<n>`; every condition it still has must be `done: true` and valid. Checking the conditions alone does not complete it. `result add --final` without `--plan` delivers the task's final plan while that plan is still open, and every `result add` answers with `remainingPlans`, the plans still undelivered; a final result with plans left does not complete the task. One history entry records the Done and `taskStatusChangedAt` is updated. Tasks whose acceptance list was changed by a direct edit that no person has confirmed (`externalEdit`), tasks with invalid conditions or plans, human tasks, and drafts are excluded; an edit of the body alone does not stop the completion. `serve` also evaluates existing tasks at startup. The check is `auto_complete_project` and `results_arrived` in `src/business/completion/mod.rs`. `result return` runs the same check for its one card (`auto_complete_task`) right after it records a final result, so it can answer whether the card is Done without waiting for `serve`. A PR merge is checked by nothing here: it is a planned result only when the plan says so, and the agent confirms the merge before it records the result.

**Final result gate.** `result add --final` (or a final plan) on an AI card in Todo or Doing that has an acceptance condition not met records nothing and fails with `acceptance_unmet`, which names the unmet conditions. The agent meets the conditions, or asks the user in its chat whether to change them, and records the final result again. A Done card taking its first late final result, `published` records, progress results, and cards of a person are not gated. The code is `refuse_if_unmet` in `src/business/results/final_gate.rs`.

**A person's check.** People check and uncheck one condition at a time from the board or remote access (`PUT .../tasks/{id}/acceptance/{condition}` with `{"done": true|false}`; see [Web API](../reference/web-api.md)). The request carries no version. FileStore reads the latest `TASK.md` under the project lock, changes only that condition, appends a history entry, and saves; so the person's choice wins over a change made since they loaded the task, and the body, the other conditions, and an agent's other edits stay. An archived task is refused (`task_archived`), and an unknown condition is `invalid_argument`. The watcher then evaluates automatic Done as for any change, so checking the last condition of an eligible AI task that already has its results moves it to Done; unchecking a condition of a Done task leaves it in Done.

**Confirming a direct edit.** The board sends the immutable `document` version it showed when the person confirmed. Under the project lock, FileStore checks that version against the current task pair before clearing `externalEdit`. A newer document returns `task_document_changed` (409) and leaves the review marker in place. The board stays subscribed to updates so the person can review the fresh document and confirm again. Automatic Done also carries the exact Markdown bytes from its eligible read through the pair save. If another edit wins first, that task is skipped for this pass. See [Saving and recovery](./saving-and-recovery.md) for which edits require review.

**Final result reminder.** The final result is what completes the card, so the progress table lists, in `finalResultMissing`, each AI task whose conditions are all met and that has no `--final` result, while it is in Todo or Doing and for 24 hours after it moves to Done (`src/business/progress/final_result.rs`). Agents record the result with `result add --final`; that is the one AI change a Done task accepts besides its planned version, and only while it has no final result (a progress result, or a second final result, still fails with `task_is_done`). See [Hook and progress output](../reference/agent-output.md).

Done tasks refuse AI changes (edit, state, epic, history, and images) and never reopen automatically; people can still edit and reopen them. An AI lane move to Done is refused with `acceptance_unmet` while a condition is unmet or the frontmatter is invalid. Tasks with zero conditions, and moves by people, are not blocked. The rules and where the code enforces them are listed in [The work model in code](./work-model.md).
