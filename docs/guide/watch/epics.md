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

The cards of these two epics are independent pieces of work, so each runs on its own. A card never waits for an earlier card of the same epic, and its details show **Run now** and the card's own **Execution log**, as a card outside an epic does (see [Start from a card](#start-from-a-card)).

## Browse all epics

Open **Epics** from the header menu to see every epic in the project, in ID order, including epics with no tasks and epics whose tasks are all done. Each row shows the number of tasks in each state: Backlog, Todo, Doing, Done, and Archived. Archived tasks count only as archived, so the five numbers add up to the total at the top right of the row.

![Epic list showing each epic's task counts, with the details of the selected epic beside it](../../images/guide/epic-list.png){.screenshot}

An epic whose cards are all Done or archived shows a **Complete** mark in the list and in its details. You do not set it: if a card comes back or you add a new one, the mark goes away. An epic with no cards is never marked, and a complete epic drops out of the progress table. Archiving stays your choice.

Select an epic to read its name, details, and images in the details column beside the list. The column stays in place, as it does in the archive, and reads "Select an epic to see its cards and details." until you select one. The pencil button in the detail header (**Edit epic**) opens the same preview as the epic label. The trash button next to it (**Delete epic**), which `BUG` and `ENHANCEMENT` do not have, opens a confirmation in the details column, as the task details do, and then deletes the epic with its details and images. Nothing is deleted while a task still belongs to the epic, archived tasks included; the confirmation says so, and you move or clear those tasks first. The edit, delete, and close icons use the same style and spacing as task and archive details. Close the details or select the row again to return to the prompt. **Back to board** returns to the board.

The details of an epic that has cards in the Backlog show a **Send N to Todo** button. It sends all of those cards in one save: either every card goes, or none does. If a card still has an open question, a window asks you to confirm it first, as when you send cards from the board (see [Backlog plans](./board#backlog-plans)). Sending a single Backlog card of an epic from the board moves only that card; to send the epic's cards together, use this button or pick the epic in the selection mode (see [An epic moves as a whole](./board#epic-moves-whole)).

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

## Epic usage {#epic-usage}

The **Epic** tab of a card and the **Progress** panel of the epic editor show how many tokens the epic used, and the cost when the provider reported one. **Total** is split into **Cards**, with the number of cards, and **Epic run**, the run of the epic itself. Nothing is shown until something has been recorded. **Not recorded** and the cost rules are the same as for a card (see [Read the usage](./board#read-the-usage)); a cost is never estimated.

## Run an epic {#run-in-order}

One epic is one session. The session works through the epic's cards, and the run belongs to the epic, not to a card. The agent gets the plan (the cards, their acceptance conditions, their planned results, and their order) and where the run stands, and chooses how to work: it may do the cards itself or hand some to subagents. The whole epic is worked on one branch. The agent pushes the branch and merges the latest main into it at each checkpoint, when a card's acceptance conditions are checked or a result is registered, and opens a pull request only when a planned result says so. You start the run from the **Run epic** button of any of the epic's cards (see the next section). There is no confirmation: the press is your go-ahead.

The epic has no agent of its own. Its cards share one: change the agent of any card that is not done, and every card of the epic that is not done or archived gets the same agent (see [When a card changes hands](../delegate/agents#when-a-card-changes-hands)). The run goes with that agent. If a card has no agent yet, the first agent with the execution role runs the epic, and the run gives it every card.

The cards move on the board as the run reaches them. A queued run leaves every card in Todo. When the session starts, the board moves the first card of the plan to Doing and shows it Running, with one history entry. The cards the run has not reached stay in Todo and idle; when the session takes one up, it moves that card to Doing, and the card shows Running too. When the run stops or ends, the cards it took up stay in Doing and no longer show Running: they show the run's state, such as Paused after you stop it. The board and the command line (`agboard show` and `agboard ls`) agree on this.

When the run stops, the board explains why and resumes some stops by itself, as for a card (see [Why a run stopped](../delegate/agents#why-a-run-stopped) and [Automatic recovery and hand-over](../delegate/agents#automatic-recovery)). When every card of the epic is Done or archived, the epic is complete; it has no planned results of its own, so a pull request for the whole epic belongs in the planned result of its last card (see [When a card is done](../delegate/agents#when-a-card-is-done)).

You follow the run in its log, which opens from the **Execution log** button of any of the epic's cards (see the next section). The epic dialog and the Epic tab of a card's details on a phone have no log button of their own.

- The run is the epic's own, so it goes on when a card becomes done or moves, and the log and the branch stay the same until the epic is done. You stop the run, continue it, and send it a note from that log; when you continue it you can choose another agent.
- The log shows the card being worked on, or why the run stopped: a card waits for your answer, the run failed, the session ended before a card was done, you stopped it, no agent can run the epic, or no card is left to run.
- The state is kept with the board, so closing the page or restarting the server does not lose it and never starts a card twice.

### Start from a card {#start-from-a-card}

The button beside a card's agent in its details usually reads **Execution log**. On a card of an epic it opens the log of the epic's run, the same log from whichever of the epic's cards you open it; on a card outside an epic it opens the card's own log. Three cases differ:

- **A card of an epic that has never run.** On every card of the epic that is not done, the button reads **Run epic** instead, at the same size. Pressing it starts the run of the whole epic, not only that card, and opens the log of that run. When the epic cannot start yet, for example because no agent can run it, the button is disabled and the line beside it says why. Once the epic has run, the button reads **Execution log** again, also after you stop the run. While the card itself runs or waits to run alone, for example when the board starts it after `agboard mv <id> todo --force`, the button reads **Execution log** and opens the card's own log.
- **A card whose earlier card is not done.** The card shows **Waiting for its turn**, but its **Execution log** still opens. The log says "Card #N is not done yet." and keeps its **Run** (or **Resume**) button. Pressing it asks "Run this card before card #N is done?"; choose **Run it now** to run the card out of order, or **Cancel** to leave it. The choice is recorded in the card's history.
- **A completed card.** When the card or its epic has a recorded run, **Execution log** stays available and opens the log read-only, without the message field or the run, stop, and resume controls. Even while the epic's session is working on the next card, opening the log from a completed card is read-only and still follows new output; open it from an in-progress card to send a note or control the run. A completed card with no recorded run hides the button.

A card outside an epic that has never run shows **Run now** instead; see [Choose the tool of an agent](../delegate/agents#choose-the-tool). A card of the `BUG` or `ENHANCEMENT` epic behaves like a card outside an epic: it shows **Run now** until it has run and then its own **Execution log**, never **Run epic** or **Waiting for its turn**, even when the epic has run as a whole before.

The cards of any other epic run only in the epic's run, and the board never starts one of them alone. A note to a stopped card of the epic waits for the epic's run instead of resuming the card's own session, the board's automatic recovery leaves the card to the epic's run, and a start of the card alone through the API is refused. To carry out such a card, start the epic's run with **Run epic**, or continue it with **Resume** in the epic's log. An orchestrator chat you approved can start it too, when you ask it to run the epic (`orchestrate run-epic`; see [Manage the board from a chat](../reference/cli#orchestrate)).

The one exception is a card you explicitly asked an orchestrator chat to run alone (`orchestrate run <id> --force`; see [Manage the board from a chat](../reference/cli#orchestrate)). Its **Execution log** opens the card's own log instead of the epic's, and that run continues the usual way: **Resume** in the log, a note, the answer to a question, and the board's automatic recovery all continue it, also after the server restarts. The exception ends once the epic's run takes the card over; after that, the card follows the epic's run again.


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

The progress table is what agents read to choose their next task. It groups Todo and Doing tasks under their epics, with a separate group for work without an epic. Done, archived, and Awaiting answer tasks are left out; an open question stays on the board until it is answered, and `show` or `snapshot` shows it. User-owned tasks and drafts stay in the table for context, but agents skip them when choosing work.

Each entry lists the task ID, title, owner, column, agent state, acceptance counts, and the path of its `TASK.md`. Epic entries include the path of `EPIC.md` (`documentPath` in JSON). Bodies, history, and images are not included: the agent reads only the files it needs for the work it chose. Hooks give agents this same table.

The table also has a `nextTasks` list (`Next tasks` in the text output) of up to three recommended tasks: a Running AI task in Doing with no history entry for 30 minutes comes first (`why: stalled`), then AI-owned Doing tasks that are idle or paused and do not wait for an answer (`why: resume`, work to pick up again), then AI-owned Todo tasks (`why: next_in_epic`), each in the table's order. Each entry also shows the task's run state (`agentStatus`). Drafts, tasks that are Awaiting answer, Running tasks that are not stalled, and your own tasks are never listed. Dependencies between tasks are written in the epic details and are not evaluated, so agents read the `EPIC.md` before they start one.

By default the table leaves out tasks waiting for a decision and finished tasks. Add them when you need the whole picture:

```sh
agboard progress --include-awaiting-answer --include-done 5
```

- `--include-awaiting-answer` adds a "Waiting for a decision" section. Each task shows the start of its question (`question` in JSON).
- `--include-done COUNT` adds a "Recently done" section with the most recently completed tasks, newest first. Only tasks of epics that still have Todo or Doing work are included, so finished epics and tasks without an epic stay out. Archived tasks are never included.
- Without these options the output is the same as before. To give agents these sections, add the same options to the hook command, for example `agboard hook --agent claude --include-awaiting-answer --include-done 5`.
- A session that the board started with **Run now** or **Run epic** sees only its own cards in the table the hook adds (the card, or the cards of the epic), including these sections. `agboard progress` always prints the whole table.

Epics appear in ID order. Within an epic, the `waves` list decides the order of its tasks, and tasks not listed follow in ascending ID order. Work without an epic is also sorted by ID. Epics with no listed tasks are left out.

## Next

- [Working with agents](../delegate/agents): how agents use the table.
- [Markdown file format](../reference/file-format): the `waves` list and the rest of `EPIC.md`.
