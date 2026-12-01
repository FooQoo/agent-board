# TASK.md and EPIC.md format

**All task operation history and recorded decisions live only in the top-level `history` YAML frontmatter of `TASK.md`.** Each entry has exactly two keys: `at` (timestamp) and `reason` (content). Do not store chronological history in the Markdown body, an execution log section, or `task.json`.

The completion conditions of a task (`TASK.md`) are in `acceptance` frontmatter and the board reads them. The body holds the task plan, acceptance verification results, and artifact references; no heading is required. Record decisions and their grounds in history, as the history rules describe. `EPIC.md` has no history. Its reference conditions remain ordinary Markdown in its body, without acceptance frontmatter or a separate conditions editor. It may use `waves` frontmatter for task order.

Templates for a new task and a new epic: `agboard skills task-template` and `agboard skills epic-template`.

## The frontmatter

This is creation input; the board generates the initial history entry when it creates the task:

```markdown
---
acceptance:
  - id: AC-1
    text: The setup guide covers the supported installation steps.
    done: false
history: []
---
```

- `acceptance`: a list. Each item has three keys and no others:
  - `id`: `AC-` followed by a positive number without a leading zero. Unique in the file.
  - `text`: one to 2,000 characters after trimming. Write it so that it can be verified. The board draws it as Markdown, like the task body.
  - `done`: `true` or `false`.
- `history`: a required top-level list in stored `TASK.md` files. An empty list is valid, even when `acceptance` is empty. New-task input may omit it or supply `history: []`; created tasks get a generated initial entry.
- `questions`: an optional list of the project question IDs the task refers to, such as `[Q-12, Q-15]`, without duplicates. `message ask --task` and `message link`/`message unlink` maintain it. While any of them is open, the task reads as `awaitingAnswer: true`; `agentStatus` stays `idle`, `running`, or `paused`.
- `plannedVersion`: an optional top-level string, the release a task is planned for, such as `v1.8.0`. Absent means unplanned. Quote a name that looks like a number (`"1.8"`); a number or a list is shown as a defect. The versions of a project are the file names of `docs/release/*.md` in its Docs (`v1.8.0.md` lists `v1.8.0`). Prefer `edit --planned-version <v>`, `--release-version` or `--unplanned`, which check the name against that list and add a history entry; a hand edit is also read, and any text is shown as written. Do not edit it on a draft task.
- An `EPIC.md` may have `waves`, a list in which each item is one wave: a task ID (`566`) or task IDs joined by commas (`569,570,571`). Tasks in one wave can run in parallel, and a wave starts only when every task of the earlier waves is Done, so put tasks that depend on each other in later waves. Task IDs are distinct positive numbers; unlisted epic members follow in ascending ID order. Set it with `epic edit --waves 566 572 569,570,571` (one value per wave) or by editing `EPIC.md`. This is independent of lane order.
- Other frontmatter keys are preserved when the board writes the file. An `EPIC.md` without frontmatter is entirely body text; its reference conditions are not parsed by the app.
- Earlier versions named this file `PLAN.md`; Remote Agent Project renames it to `EPIC.md` on the first read of the project. If an epic folder has both files, do not choose between them yourself; report the conflict to the user.

## Task history

The following is an illustrative stored entry, not a note to copy into a new task template:

```yaml
history:
  - at: "2026-10-15T01:30:00Z"
    reason: "Verified the setup guide links and recorded the result in the task body."
```

`at` must be a UTC string in the exact `YYYY-MM-DDTHH:MM:SSZ` format, with whole seconds and uppercase `Z`. Timezone offsets (including `+00:00`) and fractional seconds are rejected. `reason` is concise content (up to 10,000 Unicode characters, including surrounding whitespace). A supplied nonblank reason is preserved verbatim. A decision question is Markdown of up to 5,000 characters, and answer text is up to 2,000 characters. A reason is Markdown: the board draws it like a task body, with headings, tables, code, links, and images. An image attached to the same task uses the body's reference, `![caption](assets/<attachment-id>.<ext>)`. Entries have no ID, kind, actor, or transition fields. API and CLI responses return history in this same two-field shape. Question and answer lookup data is separate from history.

Remote Agent Project appends history automatically for task operations, including UI or CLI lane and state changes, questions and answers, and archive or restore actions. Missing or blank reasons generate wording from the current state. The browser's reason field is optional.

A lane or state change takes its decision and grounds in the `--reason` of `mv` or `state`; that entry is the record. For a decision that changes no state but matters later (for example keeping a card in Todo), an agent adds one entry with the grounds, the decision, and when known the condition for reconsidering:

```sh
agboard --project "<name>" history add <id> --reason "<grounds, decision, and when to reconsider>"
agboard --project "<name>" history add <id> --reason-file <path>
```

Use `--reason-file` for a reason with several lines, such as one with a table or an image. The timestamp is automatic and AI write permissions apply. Omitting or blanking the reason generates state-aware wording. Do not manually duplicate the history already added by a lane or state change or by `result add`; reading the list needs no entry. AI history writes are forbidden for drafts, archived tasks, and Done tasks. Prefer the CLI for atomic appends and timestamps. Direct Markdown appends before Doing may add entries with only `at` and `reason` while preserving current history, the body, acceptance conditions, and unknown metadata; do not edit `TASK.md` directly from Doing onward; do not replace the whole file solely to append history.

Ordinary body and acceptance edits preserve the latest history; `edit --desc-file` is not a history append operation, and it also keeps the stored `questions` refs (`history` and `questions` in its input are ignored; use `message link`/`message unlink` to change refs). Read history in the board or with `show`/`snapshot`.

## Format versions

Every shared JSON file uses `formatVersion: 1`. `task.json` stores task metadata such as the lane and owner, without history. A file with any other version is reported as unsupported and left unchanged. There is no migration, fallback, or automatic deletion. Legacy acceptance keys in `EPIC.md` remain opaque metadata, without conversion or managed condition behavior.

If frontmatter cannot be read, the board reports the file, item, and reason as a problem. The task then shows no progress and its whole text is the body. Fix the file by hand; the board does not rewrite it.

## Rules

- After verification succeeds, use `agboard acceptance check <id> <AC-n>` to mark a condition done. Keep the verification result in the task body, and save it before the final completed condition. Attach images when a visual result is useful.
- Add a condition with the next free number. Do not renumber items.
- The board automatically moves an eligible AI-owned, non-draft Todo/Doing task to Done when its final result is recorded, every planned result is delivered, and every condition is `done: true`. A task that waits for an answer is skipped until the answer arrives. Do not manually move an AI task to Done in the normal work loop; people can still move tasks themselves.
- Keep task plans, verified results, and references in the body; keep the history of operations and decisions only in the `history` frontmatter.
