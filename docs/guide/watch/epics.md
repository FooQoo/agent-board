---
title: Epics and progress
---

# Epics and progress

An epic is a management unit that groups tasks and gives them an order, so that agents know what to do next. Each epic has its own details in Markdown. This page shows how to create and order epics, edit one in the browser, and read the progress table that agents use.

## Group tasks in an epic

```sh
agboard --project "My project" epic add launch --name "Website launch" --actor ai
agboard --project "My project" epic ls --json
agboard --project "My project" epic show LAUNCH --json
agboard --project "My project" epic edit LAUNCH --document-file epic.md
agboard --project "My project" edit 1 --epic LAUNCH
agboard --project "My project" add "Prepare the preview" --assignee ai --actor ai --epic LAUNCH
agboard --project "My project" edit 1 --clear-epic
```

- Epic IDs use letters, digits, and hyphens; lowercase input is turned into uppercase.
- The details are free Markdown with optional `waves` frontmatter. Write reference completion conditions directly in the details; no heading is required.
- Use `--document-file` to set the whole `EPIC.md` text from a file, or `--document` to pass the text (use `-` to read standard input). The text includes frontmatter and can be up to 100,000 characters.
- Use `--name` or `--color '#7C3AED'` with `epic edit` to change the name or color.
- A task belongs to at most one epic.

## Default epics {#default-epics}

Every project starts with two epics, `BUG` (named Bug) and `ENHANCEMENT` (named Enhancement), so that bug reports and improvements have a place to go. A project that already exists gets them the next time the server starts. You can rename and recolor them, but you cannot delete them, even when they have no cards: their details have no delete button, and `epic rm` refuses them.

The agent skill treats these two IDs as ongoing classification epics with fixed bodies. `BUG` collects defects in existing behavior; `ENHANCEMENT` collects requests for new capabilities and improvements. Empty details are initialized once from the skill’s fixed template in the board’s language. Per-task plans, decisions, and verification stay in task bodies and history. Agents do not append progress or completion summaries to these epic bodies. They preserve a non-empty body unless you explicitly request replacing or changing it, and keep useful existing records in relevant task bodies before a replacement. Task order can still be changed. This is a skill workflow; the browser editor remains available.

The cards of these two epics are independent pieces of work. A card never waits for an earlier card of the same epic, and no wave order holds one back.

## Browse all epics

Open **Epics** from the header menu to see every epic in the project, in ID order, including epics with no tasks and epics whose tasks are all done. Each row shows the number of tasks in each state: Backlog, Todo, Doing, Done, and Archived. Archived tasks count only as archived, so the five numbers add up to the total at the top right of the row.

![Epic list showing each epic's task counts, with the details of the selected epic beside it](../../images/guide/epic-list.png){.screenshot}

An epic whose cards are all Done or archived shows a **Complete** mark in the list and in its details. You do not set it: if a card comes back or you add a new one, the mark goes away. An epic with no cards is never marked, and a complete epic drops out of the progress table. Archiving stays your choice.

Select an epic to read its name, details, and images in the details column beside the list. The column stays in place, as it does in the archive, and reads "Select an epic to see its cards and details." until you select one. The pencil button in the detail header (**Edit epic**) opens the same preview as the epic label. The trash button next to it (**Delete epic**), which `BUG` and `ENHANCEMENT` do not have, opens a confirmation in the details column, as the task details do, and then deletes the epic with its details and images. Nothing is deleted while a task still belongs to the epic, archived tasks included; the confirmation says so, and you move or clear those tasks first. The edit, delete, and close icons use the same style and spacing as task and archive details. Close the details or select the row again to return to the prompt. **Back to board** returns to the board.

The details of an epic that has cards in the Backlog show a **Send N to Todo** button. It sends all of those cards in one save: either every card goes, or none does. Sending a single Backlog card of an epic from the board moves only that card; to send the epic's cards together, use this button or pick the epic in the selection mode (see [An epic moves as a whole](./board#epic-moves-whole)).

## Order the work

An epic orders its tasks in waves. The tasks of one wave can run in parallel, and a wave starts only when every task of the waves before it is Done. Put tasks that depend on each other in later waves, and tasks that can run side by side in the same wave.

Save the waves from the command line, one value per wave. A value is a task ID, or task IDs joined by commas:

```sh
agboard --project "My project" epic edit LAUNCH --waves 3 1,2 4
```

This writes the following in the epic's `EPIC.md`: task 3 first, then tasks 1 and 2 together, then task 4.

```yaml
waves:
- 3
- 1,2
- 4
```

The entries must be distinct positive task IDs across all waves, and only current members of the epic are kept. A wave that ends up empty is dropped. Unlisted members follow in ascending ID order, and a task that no wave lists is never held back. Pass `--waves ""` to clear the explicit order. The order is independent of where tasks sit on the board. The `BUG` and `ENHANCEMENT` epics are the exception: their cards keep no order (see [Default epics](#default-epics)).

The next-task list for agents holds back a Todo task while any task of an earlier wave is not Done. Archived tasks no longer count as unfinished. Stalled work in Doing is still offered to resume.

## Edit an epic in the browser

Open an epic from its label, or from the pencil button (**Edit epic**) in its details, to edit its name, color, details, and waves. The epic opens in a preview: opening it changes nothing, and your first change makes it a draft until you save or discard. See [Preview and save](./editing#preview-and-save).

![Epic editor with a scrollable task progress panel and a full-height Markdown editor for the details](../../images/epic.png){.screenshot}

The epic editor shows the outline on the left, the name and the "Epic details (Markdown)" field in the middle, and the label, task progress list, and attachments on the right. Reference completion conditions are written directly in the details; there is no separate conditions panel.

On a tablet in portrait, such as a 768-pixel-wide window, the right column moves under the details and takes their full width, so the details field keeps room for its label and character count on one line. The outline stays on the left.

- The right column starts with progress expanded and attachments folded. Opening either panel folds the other.
- The progress list scrolls on its own, so a long list stays inside the dialog and includes finished tasks for review.
- The progress list shows the waves from top to bottom. Each wave has a header with its number ("Wave 1"), the number of tasks when it runs several in parallel, and its status: done, in progress, or waiting for the tasks of earlier waves that are not Done (for example "Waiting for #12"). The tasks of a wave sit side by side as cards, and the row scrolls sideways when there are many.
- Drag a task card the way you drag a card on the board: with a mouse or pen, press and drag; on a touch screen, drag by the handle at once, or hold the card for a moment so that a swipe still scrolls. Drop it before or after another card to reorder it, into another wave to change its wave, or on **Drop here for a new wave** at the bottom to give it a wave of its own.
- Drag a wave by the handle in its header to move the whole wave up or down.
- A wave that loses its last task disappears. An empty wave is never saved.
- With the keyboard, focus a card, press Space to pick it up, move it with the arrow keys (left and right inside a wave, up and down to the next wave), and press Space to drop it. Focus a wave's handle and use up and down the same way to move the wave.
- Tasks of the epic that no wave lists appear in a last group, **Not in a wave**, in ascending ID order. They are never held back. Drag one into a wave to order it, or leave it there.
- **Save** applies the waves. Nothing is stored before then.
- Selecting a task opens its details. Change membership in the task editor or on the command line, not in the epic dialog. The epic dialog has no Draft checkbox.
- While a person has an epic in draft, `agboard epic edit` refuses changes to its details and task order with `epic_is_draft`. Attachments and a task's membership in the epic still change.
- If a draft is left behind, choose **Finalize** in the epic's details to release it.

## Plan an epic at once {#plan-an-epic}

On the PC board, the epic's preview dialog has a folded **Planned versions** section in its right column, under the label row. Open it to give every task of the epic the same planned version in one save. It is a single dropdown. Its choices are:

- **No change** (the default).
- **Release version (vX)**, disabled while the project has no release version.
- Each version of the project, newest first.
- **Leave unplanned**.

Choose **Save**. The change is applied as the last step of the save: every task of the epic that is not done takes the version, replacing the one it had. Done tasks are left as they are. **Save** is enabled when only this field changed, and the epic itself is then left as it is. If the change cannot be applied, the dialog stays open and says that saving the planned versions failed.

There is no list of tasks and no way to leave one out here. To give one task another version afterwards, open its preview and use its **Planned version** field. See [Planned versions](./editing#planned-versions) and [Planned versions on the board](./board#planned-versions).

## Read the progress table

```sh
agboard progress
agboard progress --json
agboard --project "My project" progress --json
```

The progress table is what agents read to choose their next task. It groups Todo and Doing tasks under their epics, with a separate group for work without an epic. Backlog, Done, and archived tasks are left out. User-owned tasks and drafts stay in the table for context, but agents skip them when choosing work.

Each entry lists the task ID, title, owner, column, run state, acceptance counts, and the path of its `TASK.md`. Epic entries include the path of `EPIC.md` (`documentPath` in JSON). Bodies, history, and images are not included: the agent reads only the files it needs for the work it chose. Hooks give agents this same table.

The table also has a `nextTasks` list (`Next tasks` in the text output) of up to three recommended tasks: a Running AI task in Doing with no history entry for 30 minutes comes first (`why: stalled`), then AI-owned Doing tasks that are idle or paused (`why: resume`, work to pick up again), then AI-owned Todo tasks (`why: next_in_epic`), each in the table's order. Each entry also shows the task's run state (`agentStatus`). Drafts, Running tasks that are not stalled, and your own tasks are never listed. Dependencies between tasks are written in the epic details and are not evaluated, so agents read the `EPIC.md` before they start one.

By default the table leaves out finished tasks. Add the most recent ones when you need them for context:

```sh
agboard progress --include-done 5
```

- `--include-done COUNT` adds a "Recently done" section with the most recently completed tasks, newest first. Only tasks of epics that still have Todo or Doing work are included, so finished epics and tasks without an epic stay out. Archived tasks are never included.
- To give agents this section, add the same option to the hook command, for example `agboard hook --agent claude --include-done 5`.
- `--version VERSION`, `--release-version`, and `--unplanned` narrow the table to the tasks planned for a version, the release version, or no version. Which tasks are ready is still decided on the whole board.

Besides the table, the hook reminds the agent about every 30 minutes, while the project has tasks in Doing, to take stock of them in one call. See [Planned tasks and inventory](../delegate/inventory).

Epics appear in ID order. Within an epic, the `waves` list decides the order of its tasks, and tasks not listed follow in ascending ID order. Work without an epic is also sorted by ID. Epics with no listed tasks are left out.

## Next

- [Working with agents](../delegate/agents): how agents use the table.
- [Markdown file format](../reference/file-format): the `waves` list and the rest of `EPIC.md`.
