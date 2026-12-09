---
title: Markdown file format
---

# Markdown file format

Each task is a `TASK.md` file and each epic's details are an `EPIC.md` file. Agents and people may edit them directly; the board follows the changes. This page describes what the files must contain. To find them, see [Edit the files directly](../watch/editing#edit-the-files-directly).

| File | Holds | Edit it? |
| --- | --- | --- |
| `TASK.md` | The task's body, acceptance conditions, planned results, the questions it refers to, and history. | Yes, unless the task is a draft. |
| `EPIC.md` | The epic's details and the order of its tasks. | Yes. |
| Project documents (`board_project_docs` in `agboard.db`), `agents` | The project's agents: name, tool, roles (`planning`, `execution`), and `maxSessions`. | No. Use **Settings** → **Agents**. |
| Project documents (`board_project_docs` in `agboard.db`), `connections` | The connections the board opened for its runs and for approved chats. | No. The app writes it. |
| Message records (`board_messages` in `agboard.db`) | One question an agent asked with its answer, or one request you sent to agents. Its images are files in `qa/Q-<n>/attachments/`. | No. Use `message` commands or the board. |

## TASK.md

A `TASK.md` starts with YAML frontmatter between two `---` lines, then the body in free Markdown. The template from `agboard skills task-template` recommends the headings Background, What to do, Approach, and Verification results; they are not required:

```markdown
---
acceptance:
  - id: AC-1
    text: The setup guide covers the supported installation steps.
    done: false
  - id: AC-2
    text: Deleting a task asks for confirmation.
    done: true
resultPlans:
  - id: RP-1
    content: A report of what was made (1 to 3 lines)
    condition: When every acceptance condition is met
    final: true
history: []
---

## Background

Any headings and text you need.
```

- **Body.** The body holds the task plan, the results of checking each acceptance condition, and artifact references. No heading is required. Do not put a chronological log in the body; the history belongs in the frontmatter. Attach images when visual proof is useful.
- **New tasks.** When you create a task, `history` may be omitted or empty; Agent Board adds the first history entry. A stored `TASK.md` must have a valid top-level `history` list, even when `acceptance` is empty.

### Acceptance conditions

`acceptance` is a list. Each item has three keys and no others:

| Key | Rule |
| --- | --- |
| `id` | `AC-` followed by a positive number without a leading zero. Unique in the file. |
| `text` | 1 to 2,000 characters after trimming. Write it so that it can be verified. The board draws it as Markdown, like the task body. |
| `done` | `true` or `false`. |

Add a condition with the next free number; do not renumber. Other keys in the frontmatter are kept when the board writes the file.

### Planned results

`resultPlans` is an optional list of what the task will deliver and when, set at planning time. Each item has `id` (`RP-` and a number), `content` (what is delivered), `condition` (when it should be delivered, in words), and `final` (`true` for the final result, `false` or absent for an intermediate one). At most one item is final. An AI task is complete when its planned results have been delivered, so an AI task gets a final plan: if you leave the list out, the board adds the final one, "A report of what was made (1 to 3 lines)". Agents deliver a plan with `result add --plan RP-<n>` (see [Deliver a result](./cli#deliver-a-result)); the delivery is recorded in the task's state in the database, not in this list. `edit --desc-file` replaces the whole list, so keep the plans that stay. The field-by-field rules are in the [developer guide](../../dev/reference/files.md#result-plans).

### Questions

`questions` lists the project questions the task refers to:

```yaml
questions: [Q-12, Q-15]
```

- Each value is a question ID such as `Q-12`, and a list must not repeat one. Leaving the key out, `null`, and an empty list all mean no questions.
- `message ask --task` and `message link`/`message unlink` change this list for you. You can also edit it like any other part of the file.
- Any task shows Awaiting answer while any question it lists is open (archived tasks excepted). Answered and withdrawn questions do not keep it waiting. A listed message file that cannot be read keeps it waiting too.
- The questions themselves are stored in the project, not in the task; see [Decisions](../delegate/decisions).

### History

`history` lists what happened, oldest first. Each entry has exactly two keys:

```yaml
history:
  - at: "2026-10-15T01:30:00Z"
    reason: "Verified the setup guide links and recorded the result in the task body."
```

- `at` is a UTC string in the exact form `YYYY-MM-DDTHH:MM:SSZ`, with whole seconds and an uppercase `Z`. Offsets (including `+00:00`) and fractional seconds are rejected.
- `reason` is the content, up to 10,000 characters.
- The list may be empty in a stored file. The API and the CLI return history in the same `at`/`reason` shape.

Agent Board adds an entry whenever an operation happens: a move, a state change, a question and its answer, archiving and restoring, and automatic completion. The browser's reason field is optional; a missing or blank reason is generated from the current state. The History tab, `show`, and `snapshot` all read the same history.

History keeps the decisions and grounds a reader needs later, not a log of every step. A decision that changes the lane or run state goes in the `--reason` of that move or state change, and the entry it records is the one record. A decision that changes no state but matters later is added once with [`history add`](./cli#report-work), with the grounds, the decision, and when known the condition for reconsidering. Example: "The public wording depends on the result of checking on a real device, so the card stays in Todo until that check is done." Reading the list needs no entry, and a result added with `result add` records itself. Agents do not ask for approval each time. The command assigns the timestamp, appends atomically, and applies AI write permissions: an AI cannot append to drafts, archived tasks, or Done tasks. A direct edit may append entries that have only `at` and `reason` and must keep the existing history, body, conditions, and other metadata; do not rewrite the whole file just to append history. Ordinary body and condition edits keep the latest history, and `edit --desc-file` ignores any `history` and `questions` in its input and keeps the stored ones.

### Check conditions and finish

Mark a condition `done: true` only after you have verified it. Keep the verification result in the body, and save it before you save the last completed condition.

A task is complete when the results it planned have been delivered. While the server runs, an AI task finishes by itself when all of these hold. The agent hook starts the server when it is not running, so this works while an agent only edits files.

- It is AI-owned, not a draft, not archived, and in Todo or Doing;
- it has at least one valid condition, and every condition is `done: true`;
- the agent recorded its final result, and every result in `resultPlans` has been delivered;
- nothing waits for your answer.

Checking the last condition is not enough on its own. If the agent records the final result while a condition is unmet, the board holds the result and asks you what to do. Tasks that wait for an answer are skipped until it arrives. User-owned tasks, drafts, tasks with invalid conditions, and tasks with no conditions do not finish automatically. A Done task is read-only for agents and never reopens by itself. If you reopen one without unchecking a condition, it can finish again. See [When a card is done](../delegate/agents#when-a-card-is-done).

## EPIC.md

An `EPIC.md` holds the epic's details in free Markdown. Write the epic's reference completion conditions directly in the body as ordinary Markdown; they are not parsed as acceptance data, and an epic has no history.

Its frontmatter may hold a `waves` list. Each item is one wave: a task ID, or task IDs joined by commas. The task IDs are distinct positive numbers. The waves set the order in the epic's progress panel and in the CLI progress table, independently of the board columns. Tasks of one wave can run in parallel, and a wave starts when every task of the earlier waves is Done:

```yaml
waves:
- 3
- 1,2
- 4
```

An `EPIC.md` without frontmatter is entirely body text. Save the order from the CLI with `epic edit --waves` or by editing the file. The wave editor in the epic's progress panel saves it too (see [Epics](../watch/epics)). Legacy `acceptance` keys in an `EPIC.md` are kept as opaque metadata and are not converted.

## When a file is invalid

If the frontmatter cannot be read (invalid YAML, a missing key, a duplicate ID, an empty text), the board reports the file, the item, and the reason as a problem. The task then shows no progress and its text is shown in full as the body. The board never rewrites the file to fix it; fix it by hand and the next read shows it normally.

A task's or epic's state is a row in `agboard.db`, not a file, so it has no file to edit. An epic's record declares `formatVersion: 1`, and the board also reads `formatVersion: 2` there, which a Backlog epic uses; every other JSON file declares `formatVersion: 1`. A file with any other version is unsupported: the board reports it and leaves it unchanged, with no migration, fallback, deletion, or reset.

## Next

- [Troubleshooting](../operations/troubleshooting): a task missing from the board or a warning about a file.
- [CLI reference](./cli): the commands that change these files for you.
