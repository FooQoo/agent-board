---
title: The board
---

# The board

The board is where you watch the work and step in while the agent keeps going. You see what is moving and what is waiting, and you can move a card without stopping the agent, and check a condition or rewrite a task while it is not working on that task; it follows the change the next time it reads the board. This page covers the daily actions; the ideas behind them are in [The work model](../work-model).

The board never starts, stops, or watches an agent. Each agent reads its tasks with the CLI and reports on them itself (see [Working with agents](../delegate/agents)). When an agent needs a decision from you, it asks in its own chat, not on the board. To see at a glance which chats are working, waiting for you, or done, open the [Lamp](./lamp).

## Add work

Agents create tasks from what you ask for in the chat. The board has no form for adding a task by hand. An agent adds one task with `agboard add`, or a whole plan in one call with `agboard add --batch` (see [Planned tasks and inventory](../delegate/inventory)); you can run the same commands yourself (see [CLI](../reference/cli)). A new task appears at the end of Todo, or in the Backlog when it is a plan that must not start yet. The owner cannot be changed after the task is created.

## Read a task {#read-a-task}

Select a task to open its details on the right. The tabs show:

| Tab | Shows |
| --- | --- |
| **Description** | The task's body. |
| **Conditions** | The task's own acceptance conditions and its progress. |
| **Results** | What an agent delivered for you to look at, newest first. See [Read a result](#read-a-result). |
| **History** | What happened, newest first, each entry with its time and reason. See [History](#history). |
| **Epic** | The details of the epic the task belongs to, if any. |

![Task details panel with the Conditions tab showing the task's acceptance conditions](../../images/guide/card-detail.png){.screenshot}

The header of the details reads from top to bottom:

- **First row.** The task number, and next to it the epic label if the task belongs to an epic. Choose the label to open the epic. At the right end are **Open full screen**, the archive button (on the Archive screen, **Restore** and the delete button), and the close button.
- **Title.**
- **Bottom row.** The state. For a task you own, a person icon follows it.

The bottom row shows one state. A task in progress shows the run state its agent reported, such as **Running** or **Paused**; any other task shows the task's own state, such as **Backlog**, **Todo**, or **Done**. The header shows no robot icon and no "AI" label. The phone's task drawer uses the same rows.

The panel on the right shows the selected task. The Conditions tab lists the task's own acceptance conditions with a progress bar. Each condition is drawn as Markdown, like the task body, so it can hold links, code, and images. An epic's own reference conditions stay in its Markdown details.

You can check and uncheck a condition in the Conditions tab. The change shows at once and is saved right away; if it cannot be saved, the checkbox goes back and a message says so. Your choice is saved over the latest file, so it wins even if an agent changed the task after you opened it, and the rest of the file, including the agent's other changes, stays. The history records that a person checked or unchecked the condition.

- Checking conditions alone does not complete an AI-owned task. It moves to Done by itself once its final result is recorded, every planned result is delivered, and every condition is checked, so checking the last condition completes a task that already has its results (see [Automatic Done](#automatic-done)).
- Unchecking a condition of a task in Done leaves it in Done. Move it yourself if work should continue.
- An archived task's conditions cannot be changed. To change a condition's text, restore the task and open its preview.

While an agent reports that it is working on a task (**Running**), the details do not let you change it. The condition checkboxes and the archive button are greyed out and disabled, and pointing at them says why. The full-screen preview still opens, read-only. As soon as the agent reports another state, the controls work again without reopening the panel. A task that is paused or idle can be changed as before. This is the same on the PC board and on a phone.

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

### History {#history}

The **History** tab is the task's record of what happened: every move, every change of run state, every condition checked or unchecked, and the work notes the agent adds with `agboard history` as it goes. Each entry has a time and a reason, newest first. Entries are only added; nothing in the history is edited or removed. Read it to see where the work stands and why, without asking the agent.

## Move a task

On a touch screen, press the grip at the left of the card's header and move your finger to drag at once. Pressing elsewhere on the card and holding for a moment also drags it, and a quick swipe scrolls the column instead.

On a touch screen the buttons, tabs, and theme tiles are at least 44 px high, and a dialog opens without raising the on-screen keyboard. Tap a field to start typing. On a tablet, the dialog then moves into the space above the keyboard and makes room for the field you are typing in: its margins and buttons get smaller, and panels you are not typing in, such as the editor's outline and attachments, fold away until the keyboard closes.

The header keeps the product name, the project switcher, and the **Version filter** button. Every pair of items is the same distance apart, at every window width. The project switcher lists every project: on the PC board a dropdown menu opens below the button, and on a phone a bottom sheet opens. Choose a project to switch to it; the checked row is the project you are on. In the menu, the arrow keys move between projects, typing the first letters of a name jumps to it, and Escape closes the menu. **Docs**, **Epics**, **Archive**, **Lamp**, and **Settings** are in the menu button at the right end of the header, at every window width, so the project name and the version are never cut short. Each item keeps its icon and its name, and on a touch screen each is at least 44 px high. The menu lists the same five items, in the same order, on every screen. The project name is the same switcher button on every screen, and **Back to board**, with its arrow, is the same on the Epics, Archive, and Lamp screens. The item for the screen you are on is highlighted and cannot be chosen; the others open their screen or dialog directly. **Docs**, **Epics**, and **Archive** are disabled until the board has loaded and while a card form or a confirmation is open. **Settings** always works.

Drag a task to another column to move it. The move is made at once, with no confirmation: the card is in its new column before the server answers, and the history records a reason generated from the move.

Moving a card never starts or stops an agent: the card is simply in its new column, and the agent sees the change the next time it reads the board.

If an agent or another browser moved the task after the board last showed it, the move is not made. The card goes back to the column it was in (the one it is in now), and a short notice names that column. If the move fails for any other reason, the card also goes back and a notice says it stays where it was. Drag it again to move it from there.

These short notices appear as a card at the top of the screen: at the top right below the header on a wide screen, and at the top center on a phone. Each has an icon for what happened, goes away by itself after a few seconds, and closes when you click or tap it.

The columns mean:

| Column | Meaning |
| --- | --- |
| Backlog | Settled plans that must not start yet. See [Backlog plans](#backlog-plans). |
| Todo | Work that has not started. |
| Doing | Work in progress. AI-owned tasks also show a run state. |
| Done | Completed work. |

AI-owned tasks in Doing show one of three run states: **Idle**, **Running**, or **Paused**. The state is what the agent last reported with `agboard state`, stored as it is; the board never works it out. An agent reports **Paused** only for a task it is no longer working on, after the stalled-task reminder flags it and records the reason in the history. Tasks in Todo and Done, and tasks you own, show no state label. Cards and the task detail show these labels on the PC board and on the phone. Next to its number, every card shows who owns it, on the PC board and on the phone: a robot icon for an AI task and a person icon for yours.

Moving a task to Todo or Done resets its run state to Idle; reordering inside Doing keeps it. Every change and its reason stay in the history.

### Automatic Done {#automatic-done}

An AI card moves to Done by itself when the results it planned have been delivered: it needs at least one acceptance condition and one planned result, and the agent records a final result when it has verified the conditions. When the final result is recorded, every planned result is delivered, and every condition is checked, the card moves to Done without anyone moving it, and the history records why.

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

When you ask an agent for a plan only, it puts the plan in the Backlog: settled plans that must not be started yet. The Backlog is the first lane of the board, before Todo. It means "do not start", and agents never start it. Its header shows its own count, and its cards have a dashed outline and a **Backlog** label in their details, so they are easy to tell from Todo. You can open a plan, read it, and edit it like any other card; the Backlog has no editor of its own. The agent cannot move it or change its state.

Plans are corrected in the chat with the agent. A request to carry out the work, instead of a plan, creates ordinary Todo cards.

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

A send that went through shows no notice, unless an epic moved: then a notice says which epic and how many cards went to Todo. If a send fails, or only some of the picked cards went, a notice says so. Agents cannot move a card out of the Backlog to any lane.

You can also take a card back. Only you can do it, and only for a Todo card that has not been started: on the board, drag it onto the Backlog lane; on the phone, hold the card and swipe it to the right, then choose the Backlog button. The card becomes a Backlog plan again and agents stop treating it as work to pick up. A card that has been started, or one an agent tried to move, is refused, and the notice shows the reason the server gave.

You can also send a plan from the command line: `agboard mv <id> todo --actor human` for a card, or `agboard epic send <EPIC-ID> --actor human` for an epic (see [CLI](../reference/cli)). `agboard mv <id> doing --actor human` (or `done`) moves a Backlog card straight to that lane.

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

On the phone, the top bar shows the logo alone, with the project switcher and the same version button beside it. The three are spaced evenly, with the same gap between each pair and the same room on the left and right, and the project takes the width the others leave. When the bar is short of room, a long project name is cut with an ellipsis; the version button keeps its size. Opening the button shows a bottom sheet with the same **All** row, the versions newest first with the release version marked by a ★, and the top row for typing a new version. The filter works as on the PC: it starts on the release version, keeps the cards with no planned version, never filters the Backlog, and changes only this screen. The lane tabs count the cards that are shown. At the bottom of the sheet, **Make the shown vX the release version** works as on the PC: it appears only while a version other than the release version is shown.

To change a task's plan on the phone, open the task. Its header has four rows: the number and the epic, the title, the state, and then the planned-version tag on a row of its own, just above the tabs. The tag stays in that fourth row whether it shows a version or **Unplanned**, however wide the screen is and however the title wraps. It is the same tag as on the card, with no button frame or down arrow around it, so the release version and **Unplanned** look the same as on the card. Tap the tag to close the task's drawer and open a bottom sheet with the project's versions, newest first, the release version marked with a ★, and **Unplanned** at the end. Choosing a row saves it at once, and the card's tag on the board shows the new version; choose **Unplanned** to take the plan off. Choosing the version the task already has changes nothing. Closing the sheet, with or without a choice, returns to the board; the task's drawer does not open again. The plan can be changed in every lane, including Done, but not while an agent is working on the task, the same as on the PC. If the save fails, or the plan was changed elsewhere in the meantime, nothing is overwritten: a notice at the top of the screen says so and names the version the task has now, and you open the task to choose again. For the PC, see [Planned versions](./editing#planned-versions); to plan the tasks of an epic together, use the PC and see [Plan an epic at once](./epics#plan-an-epic).

## Narrow windows and phones {#narrow-windows-and-phones}

When the window is narrower than 768 pixels, and on a phone, the board shows the mobile layout instead of the lanes side by side: tabs for Backlog, Todo, Doing, and Done with their counts, one lane at a time under them (the board opens on Doing), and a bottom bar with **Board**, **Lamp**, **Archive**, and **Settings**. Tap a tab or swipe sideways to change lanes. Choose a task to read it in a drawer and check its conditions. Hold a task and swipe it to move it to the next lane or to archive it (swiping a Todo task to the right shows a button that takes it back to the Backlog if nobody has started it; a Backlog plan has nothing to its left, so swiping it to the right does nothing, and swiping it to the left shows a button that moves that one plan to Todo and the archive, as in the other lanes; to send several plans at once, use the select button, or swipe the lane to the right past its start to start the selection mode, see [Backlog plans](#backlog-plans)), swipe left past the end of the Done lane to start the archive selection with every completed task picked (see [Archive](#archive)), and use **Archive** in the bottom bar to review archived tasks and restore one by swiping it left. **Lamp** in the bottom bar shows the [Lamp](./lamp). The project switcher stays in the header; settings are in the bottom bar. Editing tasks is for a wider window.

On a touch screen such as an iPad in landscape, the lanes stay at least 240 pixels wide when they would be narrower beside the details panel. The board scrolls sideways to reach the lanes that do not fit, and the last lane has the same space at its right edge as the first has at its left.

On a tablet in portrait, such as a 768-pixel-wide window, the four lanes share the width so that none is cut at the right edge, and a button whose label does not fit on one line wraps it onto a second line. When a task is open beside the lanes, two lanes are shown at a time. The lanes scroll sideways one lane at a time and always stop at a lane's edge, and the lane of the open task is brought into view. A shade and an arrow button at the left or right edge show that more lanes are on that side; select the arrow to bring the next lane in.

The layout follows the window as you resize it. The project you chose stays when you switch between the two layouts. Drawers follow the same single-screen switching rule as PC dialogs: opening **Archive**, **Settings**, **Color theme**, a task's planned versions, or a confirmation closes the drawer that was already open, and closing the new drawer returns directly to the board without reopening the previous one. The mobile layout is described in [Remote access](./remote-access).

## Switching dialogs {#switching-dialogs}

Only one modal dialog stays open on the PC board at a time. When you switch from one dialog to another, the previous dialog closes first so only the new dialog is active.

- **Settings and confirmations.** Opening **Color theme**, **Remote connection**, **Notifications**, or a standalone confirmation closes the dialog that was open before it.
- **Closing returns to the board.** When you close the active dialog with **Escape**, the close button, or a confirmation action, you return directly to the board and keyboard focus moves back to an operable control on the board. The previous dialog does not reopen by itself.
- **Unsaved input protection.** If a dialog has unsaved edits (such as an editor), switching asks before discarding your input. Choosing **Keep editing** returns you to the form with your input intact.

## Updates

The board updates itself when a change is saved, whether an agent made it or another browser on this PC did. There is no refresh button; reloading the page reads everything again.

The board follows changes while a details panel is open beside it. When an agent moves the task or checks a condition, the card and the panel show it at once, so you can read a task and watch its progress together.

While an editor or a dialog is open, automatic updates wait, so the text you are editing does not move. They are applied about three seconds after you close it.

## Settings

Open **Settings** to choose the language (English or Japanese) and the color theme (24 themes: 12 colors, each in light and dark).

The choice is saved on this PC, so every browser on this PC shows the same language and theme. Changes apply at once to the other open pages, including other browser windows and remote access, without a reload. The first start uses English and light blue; the board does not follow the browser or OS settings. Task text is not translated. CLI help, errors, and JSON values stay in English.

The width of the detail panel is not part of these settings. Each browser keeps its own width. On a tablet or in a window narrower than 1100 px, the panel is shown only while a task, an epic, or an archived task is open, so the empty board keeps all four lanes in view.

The **Color theme** row shows the current theme's swatch and name. **Change** opens the picker with 12 light and 12 dark colors. Choose a swatch to preview the theme on the whole page. **Save** keeps the theme and closes the picker. While the theme is being saved, **Save** shows a spinner before its name and cannot be pressed again. **Cancel** or closing the picker restores the saved theme. If saving fails, the picker shows an error.

Closing the picker returns to the board. On a PC, keyboard focus returns to the board too. On a phone, the swatch grid and the two equal-width buttons fill the sheet's content width. Each swatch has a touch target of at least 44 px.

Below the theme, rows open other features. Each has an icon, a title, one line of description, and a button:

- **Remote connection** with **Connection settings** opens the setup for checking the board from a phone through Tailscale; see the [remote access guide](./remote-access). It is on the PC only.
- **Notifications** with **Notification settings** opens the dialog that chooses what the board may tell your phone about; see [Notifications](#phone-notifications).

On both the PC and a phone, **Color theme**, **Remote connection**, and **Notifications** close Settings when they open. Closing any of them returns directly to the board without reopening Settings.

![Settings dialog with the language switch, the Color theme row, and the Remote connection and Notifications rows](../../images/guide/settings.png){.screenshot}

The dialog has a language switch and one row for the color theme. On a narrow window the button of each row moves under its description.

### Notifications {#phone-notifications}

Choose which notifications the phone gets, turn them on or off, and read what each kind opens in [Notifications in the app](./remote-access.md#notifications).

![The board in a dark theme](../../images/guide/board-dark.png){.screenshot}

The same board after choosing a dark theme.

## Next

- [Lamp](./lamp): see which agent chats are working, waiting for you, or done.
- [Epics and progress](./epics): group tasks and see what to do next.
