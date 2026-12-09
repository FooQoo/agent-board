---
title: The board
---

# The board

The board is where you watch the work and step in while the agent keeps going. You see what is moving and what is waiting, and you can move a card without stopping the agent, and check a condition or rewrite a task while it is not working on that task; it follows the change the next time it reads the board. This page covers the daily actions; the ideas behind them are in [The work model](../work-model). When the agent stops to ask you something, you answer in [Decisions](../delegate/decisions).

## Assign a card to an agent

Open **Settings → Agents** to register agents with a name, a tool, a role, and a limit on how many sessions it runs at once. The list shows whether each agent is in use or waiting. The board starts every session itself and gives it its connection, so there is nothing to connect (see [Working with agents](../delegate/agents)).

Each AI card shows the assigned agent's icon. Open the card and choose the agent's name to see the other agents. On a PC, the choices appear in a dialog. On a phone, they appear in a bottom sheet. Choose the agent who should take over. The card stays in its lane. A card that an agent you started yourself marked Running goes back to waiting for the new agent. A run that is waiting to start, for example for a free session, starts with the new agent. While an agent is working on the card, its name is greyed out and cannot be chosen; you can change the agent once the run stops. The board keeps to this rule even when the change comes from elsewhere, such as `orchestrate assign` or `epic assign`: while the board runs a card and it shows **Running**, its agent does not change.

If the project has no agent at all, the list says so. Choose **Add agent** at the bottom to register the first agent with its name, tool, and role; give it the execution role to work on the project’s AI cards. Existing AI cards without an explicit assignment then use it, because a card that names no agent goes to the first agent with the execution role.

## Add work

1. Select a project in the header and choose **Ask AI**.
2. Write what you want done, attach images if they help, and choose **Send request**. The request is not a task: it goes to the agents as a message, and it counts under **Your requests** in the band above the lanes, where the list shows it as **Waiting to be picked up**, until an agent receives it.
3. When the request is sent, the Messages list opens on the **Your requests** tab, on the PC and on the phone, so you see the request at once. If sending fails, the form stays open with your text and images.

On a phone, the form is a bottom sheet. While the keyboard is open, the chosen card, its choices, and the image thumbnails fold into one line above the toolbar, such as `#552 Jump from a result… · Send note · 2 images`, so the text field keeps room to type. When the card waits on an answer, its question stays above that line, cut to two lines, so you can read it while you answer. The **Image**, **Card**, agent, and send buttons stay. When the keyboard closes, the card, the choices, and the thumbnails come back as they were.

On a phone, choosing another item in the bottom bar while the request form is open closes the form and shows that item. If you have typed text or attached an image, the board asks before discarding them, and choosing to keep editing leaves you on the form.

The board has no form for adding a task by hand. Agents create tasks from your requests, and you can also add one with `agboard add` (see [CLI](../reference/cli)). A new task appears at the end of Todo. The owner cannot be changed after the task is created.

## Read a task {#read-a-task}

Select a task to open its details on the right. The tabs show:

| Tab | Shows |
| --- | --- |
| **Description** | The task's body. |
| **Conditions** | The task's own acceptance conditions and its progress. |
| **Results** | What an agent delivered for you to look at, newest first. See [Read a result](#read-a-result). |
| **History** | What happened, newest first, each entry with its time and reason. Above the list, the card's token usage; see [Read the usage](#read-the-usage). |
| **Epic** | The details of the epic the task belongs to, if any. |

![Task details panel with the Conditions tab showing the task's acceptance conditions](../../images/guide/card-detail.png){.screenshot}

The header of the details reads from top to bottom:

- **First row.** The task number, and next to it the epic label if the task belongs to an epic. Choose the label to open the epic. At the right end are **Open full screen**, the archive button (on the Archive screen, **Restore** and the delete button), and the close button.
- **Title.**
- **Bottom row.** For an AI task: the state, the assigned agent, and the run or **Execution log** button, in that order. Choose the agent's name to change the agent. When no agent is assigned, the agent is left out. For a task you own: the state and a person icon, nothing else.

The bottom row shows one state. A task in progress shows the agent's state, such as **Running** or **Awaiting answer**; any other task shows the task's own state, such as **Backlog**, **Todo**, or **Done**. The header shows no robot icon and no "AI" label. The phone's task drawer uses the same rows.

The panel on the right shows the selected task. The Conditions tab lists the task's own acceptance conditions with a progress bar. Each condition is drawn as Markdown, like the task body, so it can hold links, code, and images. An epic's own reference conditions stay in its Markdown details.

You can check and uncheck a condition in the Conditions tab. The change shows at once and is saved right away; if it cannot be saved, the checkbox goes back and a message says so. Your choice is saved over the latest file, so it wins even if an agent changed the task after you opened it, and the rest of the file, including the agent's other changes, stays. The history records that a person checked or unchecked the condition.

- Checking conditions alone does not complete an AI-owned task. It moves to Done by itself once its final result is recorded, every planned result is delivered, and every condition is checked, so checking the last condition completes a task that already has its results (see [When a card is done](../delegate/agents#when-a-card-is-done)).
- Unchecking a condition of a task in Done leaves it in Done. Move it yourself if work should continue.
- An archived task's conditions cannot be changed. To change a condition's text, restore the task and open its preview.

While an agent is working on a task (**Running**), the details do not let you change it. The condition checkboxes, the assigned agent's button, and the archive button are greyed out and disabled, and pointing at them says why. The execution log, **Stop**, and the full-screen preview still open. As soon as the agent stops, the controls work again without reopening the panel. A task that waits for your answer, is paused, or is idle can be changed as before. This is the same on the PC board and on a phone.

On a touch screen, swipe the panel sideways to move to the next or previous tab. The next tab follows your finger, as the tabs of a task do on a phone. A mouse does not drag the panel, so you can still select text with it. A swipe that starts on a button, a link, code, an image, or a table that scrolls sideways is left to that element.

Each tab loads its text when you open it. The number on the **History** tab appears after the history has loaded.

### Read a result {#read-a-result}

When an agent delivers a result with `agboard result add` (see [Deliver a result](../reference/cli.md#deliver-a-result)), it appears in the **Results** tab. Results are listed newest first. Each one shows:

- a badge, **In progress** or **Final**, with its version and the time it was delivered;
- the title, as the heading of the result: the title the agent gave, or the first sentence of the summary when it gave none;
- the summary;
- the images, if there are any. One image is shown large; several images are a row of thumbnails that scrolls sideways. Select one to see it larger. In the larger view, swipe sideways (or press the left and right arrow keys) to move through the others; the position, such as 2 / 4, is shown below the image. A tall image fits the width and scrolls up and down inside the viewer, which stays above the bottom bar on a phone;
- the link or storage location of the main artifact, if there is one. When it is an `http:` or `https:` URL, such as a pull request, it is a link: tap or select it to open it in a new tab (on an iPhone Home Screen app, in Safari). Any other value, such as a file path or a `file:` address, is shown as text only, because the artifact may exist only on the PC.

A result is also readable on its own from an address that names the project, the task, and the version: `https://<host>/?project=<ProjectId>&task=<id>&result=<version>`. Opening it shows that task's details with the Results tab selected, and scrolls to the result and highlights it. This works on the phone through [remote access](./remote-access.md#open-a-result-from-a-link) and on the PC board, and it works even if another project was on the screen. If the task has no such version, the tab says so and lists the results it does have.

### See planned results {#planned-results}

A task can have planned results: what it will deliver and in what state. Plans are written in the task's `TASK.md` (the `resultPlans` field) and with `agboard`, not in the web UI. Agents register the result of a plan with `agboard result add --plan`; see [Deliver a result](../reference/cli.md#deliver-a-result).

When a task has plans, the **Results** tab shows each plan as a box, in the order they are planned. A box shows:

- the plan's number, and whether it is **Final** or **Intermediate**;
- **Delivered** or **Not delivered**;
- what will be delivered, and the state in which it should be delivered, after **When**.

A delivered box holds the result that delivered it, drawn as described in [Read a result](#read-a-result). A box that is not delivered is empty, and nothing in it can be operated. Results that belong to no plan stay in the list below the boxes, newest first. A task with no plans shows the Results tab exactly as above.

When you open a result from a notification, the box that holds it is shown and the result is highlighted.

## Move a task

On a touch screen, press the grip at the left of the card's header and move your finger to drag at once. Pressing elsewhere on the card and holding for a moment also drags it, and a quick swipe scrolls the column instead.

On a touch screen the buttons, tabs, and theme tiles are at least 44 px high, and a dialog opens without raising the on-screen keyboard. Tap a field to start typing. On a tablet, the dialog then moves into the space above the keyboard and makes room for the field you are typing in: its margins and buttons get smaller, and panels you are not typing in, such as the editor's outline and attachments or the question beside your answer, fold away until the keyboard closes. While the keyboard is open, a single tap on **Send request** or **Send answer** sends; the keyboard does not need to be closed first.

The header keeps the product name, the project switcher, the **Version filter** button, and **Ask AI**. Every pair of items is the same distance apart, at every window width. The project switcher lists every project: on the PC board a dropdown menu opens below the button, and on a phone a bottom sheet opens. Choose a project to switch to it; the checked row is the project you are on. In the menu, the arrow keys move between projects, typing the first letters of a name jumps to it, and Escape closes the menu. **Docs**, **Epics**, **Archive**, and **Settings** are in the menu button at the right end of the header, at every window width, so the project name and the version are never cut short. Each item keeps its icon and its name, and on a touch screen each is at least 44 px high. The menu lists the same four items, in the same order, on the board, the Epics screen, and the Archive screen. The project name is the same switcher button on every screen, and **Back to board**, with its arrow, is the same on the Epics and Archive screens. The item for the screen you are on is highlighted and cannot be chosen; the others open their screen or dialog directly. **Docs**, **Epics**, and **Archive** are disabled until the board has loaded and while a card form or a confirmation is open. **Settings** always works.

Drag a task to another column to move it. The move is made at once, with no confirmation: the card is in its new column before the server answers, and the history records a reason generated from the move.

Moving a card never starts anything by itself, and no question follows a move: the card is simply in its new column. To start the agent, use **Run now**, **Run epic**, or the resume button of the card.

When **Run now** or an epic's **Run epic** launches the agent of a card, the board moves the card from Todo to Doing and shows it Running, with one history entry. An epic's run does this for its first card; its other cards stay in Todo until the session takes them up (see [Run an epic](./epics#run-in-order)). A queued card stays in Todo until its agent is launched, and when the run ends the card stays in Doing as Paused. See [Choose the tool of an agent](../delegate/agents#choose-the-tool).

On a card of an epic, the button in the card's details reads **Run epic** until the epic has run, and starts the whole epic (while the card itself runs alone, it reads **Execution log** and opens the card's own log), and a card that waits for an earlier card can still run out of order from its log. Cards of the `BUG` and `ENHANCEMENT` epics run one by one, like cards outside an epic. See [Start from a card](./epics#start-from-a-card).

If an agent or another browser moved the task after the board last showed it, the move is not made. The card goes back to the column it was in (the one it is in now), and a short notice names that column. If the move fails for any other reason, the card also goes back and a notice says it stays where it was. Drag it again to move it from there.

These short notices appear as a card at the top of the screen: at the top right below the header on a wide screen, and at the top center on a phone. Each has an icon for what happened, goes away by itself after a few seconds, and closes when you click or tap it.

The columns mean:

| Column | Meaning |
| --- | --- |
| Todo | Work that has not started. |
| Doing | Work in progress. AI-owned tasks also show an agent state. |
| Done | Completed work. |

AI-owned tasks in Doing show one of three states: **Idle**, **Running**, or **Paused** (the run stopped). The board works them out from the run, and a short reason follows the state, such as **Paused · Stopped, can resume** or **Paused · Limit until 14:30**; the reasons are listed in [Why a run stopped](../delegate/agents#why-a-run-stopped). Tasks in Todo and Done, and tasks you own, show no state label unless they are awaiting an answer. Cards and the task detail show these labels on the PC board and on the phone. Next to its number, every card shows who owns it, on the PC board and on the phone: a robot icon for an AI task and a person icon for yours.

**Awaiting answer** is not a state but a mark: any task, whoever owns it and in any lane, shows it while it refers to an open question, and it replaces the state label. You answer from the card's **Answer the question** button or from the list of the **Messages** band above the lanes (see [Decisions](../delegate/decisions)). Running means the agent is working. When an agent asks a question about a Running task in Doing, the task is paused and the history records "Waiting for the answers to Q-1." It returns to Running by itself when the agent takes in the answers.

Moving a task into Doing or out of Doing resets its state to Idle; reordering inside Doing keeps it. Moving a task keeps its open questions. Every change and its reason stay in the history.

An AI card moves to Done by itself when the results it planned have been delivered: it needs at least one acceptance condition and one planned result, and the agent records a final result when it has verified the conditions (see [When a card is done](../delegate/agents#when-a-card-is-done)).

### Read the usage {#read-the-usage}

The top of the **History** tab shows how many tokens the card's runs used, and the cost when the provider reported one. It is for looking back, not a progress measure, so it stays small.

- **Total** gives the token total in a short form (for example `12.3K tokens`) with the cost next to it, and below it the split into input, output, cache read, and cache write.
- **Per run** opens the list of runs, newest first: the run number, when it started, and what it used.
- **Not recorded** means the provider reported nothing for that run. It does not mean the run used nothing. When some runs of a card are not recorded, the total says how many, and it counts only the runs that were recorded.
- A cost appears only when the provider reports one. Agent Board never estimates a cost from the tokens. A cost in a unit that is not a currency code, such as `credits`, is written with that unit.
- A card that has never run shows no usage.

The line that starts each run in the execution log shows the same figures (see [Watch a run](#watch-a-run)). While a run is going, the line shows its usage once the provider has reported some. A run that ended without a report reads **Not recorded**. For an epic, see [Epic usage](./epics#epic-usage).

## Watch a run {#watch-a-run}

A card the board runs shows its state on the card and in the details. Choose **Execution log** in the details to read the run as it happens: the agent's words, the tool calls, and the notes you sent. A log you open from a completed card is read-only. Closing the log never stops the run. On a PC the details stay open behind the log, so closing the log takes you back to the same card. When a run stops, the bar under the log says why and offers **Resume**; to send a note, answer, stop, or hand the run to another agent, see [Step in](../delegate/agents#step-in). The board resumes some stops by itself (see [Automatic recovery and hand-over](../delegate/agents#automatic-recovery)).

A card that is Running cannot be changed from its details: its condition checkboxes, its agent, and the archive button are disabled until the run stops.

## Change a task

To edit a task or put it in an epic, choose **Open full screen** in the details toolbar. The preview uses the same editor, and opening it changes nothing. Your first change makes the task a draft, and **Save** finalizes it. See [Preview and save](./editing#preview-and-save) for the details.

## Drafts

A draft is a task that agents must leave alone while you write it. Agents cannot change a draft, including its `TASK.md` file.

- To change an existing task, open its preview. Your first change makes it a draft, and **Save** releases it, so agents can work on the task again. The editor has no Draft checkbox.
- To drop your changes, choose **Cancel** and then **Discard and close**. The text returns to the saved version, and the history records `Discarded draft changes.`
- A running task opens read-only and cannot become a draft.

A draft is marked with a **Draft** chip on its card. If you forget to finalize, the agent cannot move or update the task.

If a draft is left behind, for example because a save failed and you closed the browser, choose **Finalize** in the task's details to release it. The **Finalize** button appears only on a draft.

### Backlog plans {#backlog-plans}

When you ask an agent for a plan only, it puts the plan in the Backlog: settled plans that must not be started yet. The Backlog is the first lane of the board, before Todo. It means "do not start", and agents never start it. Its header shows its own count, and its cards have a dashed outline and a **Backlog** label in their details, so they are easy to tell from Todo. A card with an open question carries an **Open question** mark. You can open a plan, read it, answer the questions about it, and edit it like any other card; the Backlog has no editor of its own. The agent cannot move it or change its state.

Plans are corrected through chat or requests to the AI: send the agent a request with **Ask AI**. A request to carry out the work, instead of a plan, creates ordinary Todo cards.

You send a plan to Todo from the board, or tell the agent in the chat to start it; the agent never sends on its own. A card sent to Todo goes to the end of its lane. Moving one card and sending several are two separate flows.

**Move one card.** This works like a move between any other lanes: the card is in its new lane at once, with no extra step and no notice when it went. If the server refuses, the card goes back to the Backlog and a notice gives the reason.

- **On the board**, drag a card you have not selected onto Todo (or straight onto Doing or Done; the lane under the pointer gets a dashed outline), or choose **Send to Todo** in the plan's details.
- **On the phone**, hold the card and swipe it to the left, then choose the Todo button. This moves that one card; swiping a Backlog card to the right does nothing. Backlog cards go to Todo only on the phone.

Only that card moves, even when it belongs to an epic: the other Backlog cards of the epic stay in the Backlog. To send the whole epic, pick it in the selection mode or use the send button in the epic's details; see [An epic moves as a whole](#epic-moves-whole).

**Send several cards.** Start the selection mode, pick the cards, and send them together:

- Choose the select button in the Backlog header. On the phone, choose **Select cards** at the bottom of the lane, or swipe the lane itself to the right past its start edge, the way you swipe left past the end of Done to start the archive selection. That swipe is a shortcut for **Select cards**, so you do not have to scroll to the bottom of the lane: it starts the selection mode with nothing picked, from wherever the lane is scrolled, and sends nothing. The cards are grouped by epic: each epic is one merged cell on the left that spans its cards, with a check and a thin edge in the epic color. The cards without an epic are grouped in a grey cell and keep a circle of their own; you pick one by choosing its circle or tapping the card.
- On the board, choose **Send to Todo (N)** in the bar under the lane. You can also grab one of the selected cards and drop it on Todo, Doing, or Done: all the selected cards move together, and a badge on the card shows how many.
- On the phone, a short drawer rises from the bottom of the screen with **Cancel** and **Send to Todo (N)**. It does not cover the cards or dim them: you can keep tapping cards to pick or drop them, and scroll the lane, while it is open. The drawer closes, and the selection ends and is cleared, when you choose **Cancel**, pull the drawer down by its handle, press Escape, leave the Backlog tab, or when the cards have been sent. The drawer is also the way to send with the keyboard or a screen reader.
- **A whole epic.** The details of an epic with cards in the Backlog have a button that sends all of them in one save (see [Epics and progress](./epics)).

#### An epic moves as a whole {#epic-moves-whole}

When you send a selection, the epic moves as a unit: the other Backlog cards of each picked card's epic go along. A card without an epic moves alone. Cards that are already in Doing or Done stay where they are, and an epic you are still drafting does not move its cards.

Moving one card on its own moves only that card: a drag of a card you have not selected, the swipe on the phone, and **Send to Todo** in the details. `agboard mv <id> todo` works the same way.

In the selection mode, the epic's merged cell is the only control of its cards. It is at least 44 pixels wide and high, so it is easy to press. When an epic is taller than the screen, its check stays in the part of the cell you can see, below the line at the top of the lane and above the drawer on the phone. Choose it to pick the whole epic, and choose it again to clear it; on the phone, tapping one of the epic's cards does the same. A line at the top of the lane says how many cards will move, such as `4 cards will move (epic HOTL)`, and the send button shows the same number.

All the cards move in one step: the lanes update once, not card by card. Each card that came along gets one history entry, `It moved to Todo as part of the epic's series.` A notice then names what moved: `Epic HOTL: 4 cards moved to Todo`. When two epics moved, both are named; with three or more, the first is named and the rest are counted, such as `10 cards moved to Todo (HOTL 4 cards, and 3 more epics)`.

If a card you send, alone or in a group, still has an open question, a window (on the phone, a sheet) names those cards and asks you to confirm that the questions stay open. It is the only extra step: the send waits for the check, and **Cancel** changes nothing. After the question is answered the card can start. A send that went through shows no notice, unless an epic moved: then a notice says which epic and how many cards went to Todo. If a send fails, or only some of the picked cards went, a notice says so. Agents cannot move a card out of the Backlog to any lane.

You can also take a card back. Only you can do it, and only for a Todo card that has not been started: on the board, drag it onto the Backlog lane; on the phone, hold the card and swipe it to the right, then choose the Backlog button. The card becomes a Backlog plan again and agents stop treating it as work to pick up. A card that has been started, or one an agent tried to move, is refused, and the notice shows the reason the server gave.

You can also send a plan from the command line: `agboard mv <id> todo --actor human` for a card, or `agboard epic send <EPIC-ID> --actor human` for an epic (see [CLI](../reference/cli)). With open questions, the command is refused until you confirm it with `--force`. `agboard mv <id> doing --actor human` (or `done`) moves a Backlog card straight to that lane; it is refused while the card has an open question.

## Archive

Archive finished tasks to clear the board without deleting anything.

- Archive one task from its details (not while an agent is working on it), or choose **Archive completed tasks** in the Done header to archive several at once.
- **Archive several.** The button in the Done header starts the selection mode with every done card already picked. A circle appears at the left of each card; choose a circle, or click the card (on the phone, tap it), to unpick a card you want to keep. On the board, a bar under the lane shows the count with **Cancel** and **Archive (N)**, in two buttons of the same size. On the phone, choose **Select and archive** at the bottom of the Done lane, or swipe the lane left past its end; the same short drawer as the Backlog's selection rises from the bottom, with the same two buttons. It does not cover or dim the cards. **Archive (N)** archives only the picked cards, in one save, and ends the selection mode. **Cancel** changes nothing. The drawer also closes, and the selection ends, when you pull it down by its handle, press Escape, leave the Done tab, or when the cards have been archived. **Archive (N)** is disabled when no card is picked. The archive is all or nothing: if a card moved or was deleted meanwhile, none are archived and a notice says so; pick again and retry. Dragging the selection is not supported for the archive.
- Open **Archive** from the header menu to review archived tasks, restore them to their original column, or delete them permanently. Permanent deletion is possible only from Archive.

![Archive screen listing five archived tasks with a Back to board button](../../images/guide/archive.png){.screenshot}

The Archive screen lists archived tasks with their ID, title, owner, the time they were archived, and the epic they belonged to, if any. Times are shown as month/day and hour:minute, such as 10/02 19:02, in the same format as the board and the history; a time that is not in the current year also shows the year, such as 2025/12/31 19:02. The list is ordered by the time each task was archived, newest first; tasks archived at the same time appear with the higher ID first, and a task with no recorded archive time comes last. The phone's archive list uses the same order. The list loads 50 tasks at a time: when you scroll to the end of the rows, the next page loads, and a note under the last row says the list is complete. If a page cannot be loaded, the rows already shown stay and a **Retry** button appears under them. Select a task to see its details.

The details of an archived task use the same layout as an active task. **Restore** and the trash icon for permanent deletion sit at the top right, next to the close button. Permanent deletion asks for confirmation first. While **Send to Todo**, **Archive**, **Restore**, or a confirmed deletion waits for a response, the button swaps its icon for a spinner while keeping its label and blocks repeat presses.

## Planned versions {#planned-versions}

A task can be planned for a version of the project, such as `v1.8.0`. The board shows the plan on every card, and the header's version button filters the lanes by version.

- **Tag.** A card shows its planned version in a tag at the left of its date row, next to the date and time of the last update. On the PC board the date has no "Updated" label, and it wraps below the tag when the lane is too narrow for both. The acceptance count sits in the top right of the card, under the agent status label, or in the corner when the card shows no status. On the phone the tag sits at the left of the time. The project's release version is marked **Release version** in the tag. A task with no plan shows a dashed **Unplanned** tag. A project that has never used versions shows no tag until a task is planned. The phone shows the same tag, and in a task's details it also changes the plan (see below).
- **Version filter.** On the PC board, the version button in the header, right of the project's name, shows a flag and the version the board is filtered by, or **All**. Its accessible name is "Version filter: …". When you open the board it starts on the project's release version, or on **All** when none is set. Open it to see **All** and the project's versions, newest first, with the release version marked by a ★. Choose a version to show only its cards in the Todo, Doing, and Done lanes, together with the cards that have no planned version. The Backlog is never filtered. Choose **All** to show every card again. Choosing only changes this screen; it saves nothing and does not change the release version. The filter is not kept when you reload the page.
- **Release version.** Under the list, **Make the shown vX the release version** makes the shown version the project's release version. It is hidden while **All** is shown or the shown version already is the release version. The top row of the menu is a text field: type a new version and choose the check button to add it to the project. A version number that starts with a digit, such as `3.2.0`, gets a leading `v` and is added as `v3.2.0`, the same version as typing `v3.2.0`; any other name is added as typed. Adding a version changes neither the filter nor the release version.

On the phone, the top bar shows the logo alone, with the project switcher, the same version button, and the sleep indicator beside it. The four are spaced evenly, with the same gap between each pair and the same room on the left and right, and the project takes the width the others leave. When the bar is short of room, a long project name is cut with an ellipsis; the version button and the sleep indicator keep their size. Opening the button shows a bottom sheet with the same **All** row, the versions newest first with the release version marked by a ★, and the top row for typing a new version. The filter works as on the PC: it starts on the release version, keeps the cards with no planned version, never filters the Backlog, and changes only this screen. The lane tabs count the cards that are shown. At the bottom of the sheet, **Make the shown vX the release version** works as on the PC: it appears only while a version other than the release version is shown.

To change a task's plan on the phone, open the task. Its header has four rows: the number and the epic, the title, the state with the agent and **Run** or **Run log**, and then the planned-version tag on a row of its own, just above the tabs. The tag stays in that fourth row whether it shows a version or **Unplanned**, however wide the screen is and however the title wraps. It is the same tag as on the card, with no button frame or down arrow around it, so the release version and **Unplanned** look the same as on the card. Tap the tag to close the task's drawer and open a bottom sheet with the project's versions, newest first, the release version marked with a ★, and **Unplanned** at the end. Choosing a row saves it at once, and the card's tag on the board shows the new version; choose **Unplanned** to take the plan off. Choosing the version the task already has changes nothing. Closing the sheet, with or without a choice, returns to the board; the task's drawer does not open again. The plan can be changed in every lane, including Done, but not while an agent is working on the task, the same as on the PC. If the save fails, or the plan was changed elsewhere in the meantime, nothing is overwritten: a notice at the top of the screen says so and names the version the task has now, and you open the task to choose again. For the PC, see [Planned versions](./editing#planned-versions); to plan the tasks of an epic together, use the PC and see [Plan an epic at once](./epics#plan-an-epic).

## Narrow windows and phones {#narrow-windows-and-phones}

When the window is narrower than 768 pixels, and on a phone, the board shows the mobile layout instead of the lanes side by side: tabs for Backlog, Todo, Doing, and Done with their counts, one lane at a time under them (the board opens on Doing), and a bottom bar with **Board**, **Messages**, **Ask**, **Archive**, and **Settings**; **Messages** shows the number of questions that wait on you and opens the list. Tap a tab or swipe sideways to change lanes. Choose a task to read it in a drawer, check its conditions, and answer a decision. Hold a task and swipe it to move it to the next lane or to archive it (swiping a Todo task to the right shows a button that takes it back to the Backlog if nobody has started it; a Backlog plan has nothing to its left, so swiping it to the right does nothing, and swiping it to the left shows a button that moves that one plan to Todo and the archive, as in the other lanes; to send several plans at once, use the select button, or swipe the lane to the right past its start to start the selection mode, see [Backlog plans](#backlog-plans)), swipe left past the end of the Done lane to start the archive selection with every completed task picked (see [Archive](#archive)), and use **Archive** in the bottom bar to review archived tasks and restore one by swiping it left. The project switcher stays in the header; settings are in the bottom bar. Adding and editing tasks are for a wider window.

On a touch screen such as an iPad in landscape, the lanes stay at least 240 pixels wide when they would be narrower beside the details panel. The board scrolls sideways to reach the lanes that do not fit, and the last lane has the same space at its right edge as the first has at its left. The band of messages above the lanes stays in place while the lanes scroll.

On a tablet in portrait, such as a 768-pixel-wide window, the four lanes share the width so that none is cut at the right edge, and a button whose label does not fit on one line, such as **Answer the question**, wraps it onto a second line. When a task is open beside the lanes, two lanes are shown at a time. The lanes scroll sideways one lane at a time and always stop at a lane's edge, and the lane of the open task is brought into view. A shade and an arrow button at the left or right edge show that more lanes are on that side; select the arrow to bring the next lane in.

The layout follows the window as you resize it. The project you chose stays, and an answer you have entered but not yet sent is kept when you switch between the two layouts. Drawers follow the same single-screen switching rule as PC dialogs: opening a run log, **Messages**, **Ask**, **Archive**, **Settings**, **Color theme**, a task's planned versions, or a confirmation closes the drawer that was already open, and closing the new drawer returns directly to the board without reopening the previous one. Closing a run log leaves a running agent working, and you can reopen the log at any time. The mobile layout is described in [Remote access](./remote-access).

## Switching dialogs {#switching-dialogs}

Only one modal dialog stays open on the PC board at a time. When you switch from one dialog to another, the previous dialog closes first so only the new dialog is active.

- **Execution logs.** Opening another dialog from a card, epic, or request execution log (or opening an execution log from a card or **Messages**) closes the previous screen and keeps only the new dialog open. Closing an execution log does not stop a running agent; you can reopen the log at any time to keep watching or send a note. A log opened from a completed card is read-only: you can read the conversation without the message field or run controls.
- **Settings and confirmations.** Opening **Color theme**, **Agents**, **Remote connection**, **Notifications**, or a standalone confirmation closes the dialog that was open before it.
- **Closing returns to the board.** When you close the active dialog with **Escape**, the close button, or a confirmation action, you return directly to the board and keyboard focus moves back to an operable control on the board. The previous dialog does not reopen by itself.
- **Unsaved input protection.** If a dialog has unsaved edits or text (such as **Ask AI** or an editor), switching asks before discarding your input. Choosing **Keep editing** returns you to the form with your input intact.

## Updates

The board updates itself when a change is saved, whether an agent made it or another browser on this PC did. There is no refresh button; reloading the page reads everything again.

The board follows changes while a details panel is open beside it. When an agent moves the task or checks a condition, the card and the panel show it at once, so you can read a task and watch its progress together.

While an editor or a dialog is open, automatic updates wait, so the text you are editing does not move. They are applied about three seconds after you close it.

A decision is the exception. When an agent asks for a decision, or a decision is answered or withdrawn, the board shows it at once, even while an editor or a dialog is open.

## Settings

Open **Settings** to choose the language (English or Japanese) and the color theme (24 themes: 12 colors, each in light and dark).

The choice is saved on this PC, so every browser on this PC shows the same language and theme. Changes apply at once to the other open pages, including other browser windows and remote access, without a reload. The first start uses English and light blue; the board does not follow the browser or OS settings. Task text is not translated. CLI help, errors, and JSON values stay in English.

The width of the detail panel is not part of these settings. Each browser keeps its own width. On a tablet or in a window narrower than 1100 px, the panel is shown only while a task, an epic, or an archived task is open, so the empty board keeps all four lanes in view.

The **Color theme** row shows the current theme's swatch and name. **Change** opens the picker with 12 light and 12 dark colors. Choose a swatch to preview the theme on the whole page. **Save** keeps the theme and closes the picker. While the theme is being saved, **Save** shows a spinner before its name and cannot be pressed again. **Cancel** or closing the picker restores the saved theme. If saving fails, the picker shows an error.

Closing the picker returns to the board. On a PC, keyboard focus returns to the board too. On a phone, the swatch grid and the two equal-width buttons fill the sheet's content width. Each swatch has a touch target of at least 44 px.

Below the theme, rows open other features. Each has an icon, a title, one line of description, and a button:

- **Tutorial** with **Try it** closes the dialog and shows the [first-run guide](#the-first-run-guide) again, on the screen you are using.
- **Agents** with **Manage** opens the dialog that registers agents and sets the tool of each; see [Agents](../delegate/agents).
- **Remote connection** with **Connection settings** opens the setup for checking the board from a phone with ngrok or Tailscale; see the [remote access guide](./remote-access).
- **Notifications** with **Notification settings** opens the dialog that chooses what the board may tell your phone about; see [Notifications](#phone-notifications).

On both the PC and a phone, **Color theme**, **Agents**, **Remote connection**, and **Notifications** close Settings when they open. Closing any of them returns directly to the board without reopening Settings.

![Settings dialog with the language switch, the Color theme row, and the Tutorial, Remote connection, and Notifications rows](../../images/guide/settings.png){.screenshot}

The dialog has a language switch and one row for the color theme. On a narrow window the button of each row moves under its description.

### Sleep schedule {#mode}

In settings, turn on **Sleep on a schedule** and set **From** and **Until**. On a PC, type the time in 24-hour form, such as `23:30`; `2330` and `7:05` work too. Press Enter or leave the field with Tab to set it, or press Escape to put the saved time back. Typing alone saves nothing, and the arrow keys only move the cursor. An unfinished or invalid time is not saved, and the field says why. On a phone, use the time field of the phone. A time saves as soon as it is set. From and Until must differ. The window repeats daily in the local time of the computer running Agent Board. Set a window such as 23:00 to 08:00 to sleep overnight. You can change the schedule from a PC or a phone.

The PC and phone headers always show **Sleep** with a moon icon: dimmed and not clickable while the project is awake, and in normal color during sleep. The indicator updates when the window starts and ends, even while the board is open. It also shows the number of held questions if there are any. Those questions arrive together when sleep ends. On the phone the indicator is shorter: the moon icon and the number of held questions, without the words. See [Sleep mode](../delegate/agents#sleep-mode). The schedule is saved per project on this computer.

A manual change made with `agboard mode` holds until the current window ends or, outside a window, until the next one starts. With the schedule off, it holds until you change it. In settings, choose **Follow the schedule** when the schedule is on, or **End sleep** when it is off and the project is asleep. You can also clear the manual change with `agboard mode auto`.

### Notifications {#phone-notifications}

Choose which notifications the phone gets, turn them on or off, and read what each kind opens in [Notifications in the app](./remote-access.md#notifications).

![The board in a dark theme](../../images/guide/board-dark.png){.screenshot}

The same board after choosing a dark theme.

## The first-run guide

The first-run guide runs in your browser, on the PC board and on the phone screen, and it works the same way through the remote access address. The text is the same in both. On a phone, the welcome and finish messages are centered cards. Each explanation sits at the bottom of the screen, just above the bottom bar, and the buttons are full width; two buttons in a row, such as **Skip** and **Start guide**, share the row evenly.

The guide has five steps. At each one, the cards are drawn in a frame at the top of the lane the step is about, over the dimmed board. On a phone, the screen switches to that lane for you. They are not part of your board: they are not saved, they do not change the counts, and agents never see them. While the guide is on screen the rest of the board is covered, so you cannot open or move cards until the guide ends.

1. **Ask AI.** The real **Ask AI** window (on a phone, its bottom sheet) opens with a sample request already written. Choose **Card** to pick a sample card for the request, as you would pick a real card, then press **Send request**. The request is not sent anywhere. If you close the window, **Open Ask AI** brings it back.
2. **A plan.** The request becomes an epic and cards in To do. For a plan-only request the cards wait in the Backlog, and each shows how many acceptance conditions it has.
3. **A question.** Before it starts, the agent asks a question on the first card. Choose **Answer the question** on the card to open the same answer dialog (on a phone, the same bottom sheet) that real questions use, choose an option, and send it. The answer only moves the guide on; it is not sent to the server. While a sheet is open on a phone, such as the request form, the answer sheet, or one opened from the bottom bar, the explanation shrinks to a slim strip at the top of the screen, and the sheet stops below it. The strip shows the step and its hint; the step goes on after you close the sheet.
4. **The plan starts.** The plan is sent to Todo, and the first card moves to In progress with its acceptance conditions being checked.
5. **Done.** The cards reach Done by themselves once all their acceptance conditions are checked.

If the window width changes in the middle of the guide, it continues from the same step. Any number of browser tabs can show the guide at the same time. See [Before you start](../quickstart.md#the-first-run-guide).

## Next

- [Decisions](../delegate/decisions): answer an agent's question.
- [Epics and progress](./epics): group tasks and see what to do next.
