---
title: Editing and image attachments
---

# Editing and image attachments

Tasks and epics are written in a Markdown editor. A task's completion conditions sit in a panel below the text, and tasks accept image attachments. Record verification results in the task body. Agents edit the same content as plain files in the project's shared folder. This page covers the editor and images; the file format is in [Markdown file format](../reference/file-format).

## Write tasks and epic details in the editor

![The task editor with a table of contents, a Mermaid diagram, task list, and the acceptance panel expanded](../../images/guide/editor.png){.screenshot}

The editor shows the outline on the left, the Markdown body in the middle, and the epic and image attachments on the right.

- **Formatting.** The editor supports headings, task lists, tables, code blocks, Mermaid diagrams, and images. Click an image or a diagram to enlarge it. When you enlarge an image, you can move through the other images that belong with it by swiping sideways or pressing the left and right arrow keys, and the position, such as 2 / 4, is shown below the image. The other images are the ones in the same text, the same task's attachments, or the same result. A tall image fits the width and scrolls up and down inside the view. The same view opens wherever you tap a picture. Close it with the close button, the Esc key, or a tap outside the image. To zoom an enlarged image, pinch it with two fingers on a phone, or pinch on a trackpad (or hold Ctrl and scroll the wheel). The image zooms up to 5 times and the page behind it does not zoom. While zoomed in, drag with one finger to move around the image, and double-tap (or double-click) to return to the normal size. Moving to another image also returns it to the normal size. Apart from an enlarged image, the screen does not zoom: a pinch or a double tap leaves it as it is, and tapping a text field on a phone does not zoom in.
- **Outline.** Use the outline to jump to a heading in the body. Edit acceptance conditions in the panel below the body.
- **Saving.** **Save** writes all of the dialog's changes together. Record verification before you check off a completion condition.
- **Conditions.** When you create or edit a task, its acceptance conditions sit in a panel below the body, which starts folded. Expand it to edit them; a long list scrolls inside the panel. Conditions have stable IDs and cannot be reordered. To read conditions on an existing task, use its **Conditions** tab. An epic has no conditions panel: its reference conditions are ordinary Markdown in its details.
- **Before an AI card starts.** An AI card needs at least one condition before you can send it to Todo or move it to Doing, and a card created straight in Todo needs one at creation. Without one, the board refuses with a notice that says to add a condition and changes nothing. A card in the Backlog can be saved without conditions, and a card that is yours needs none. If you leave out the planned results, the board adds one final result, "A report of what was made (1 to 3 lines)", when the card leaves the Backlog.

For the epic dialog (name, color, details, and task order), see [Epics and progress](./epics). For drafts, see [The board](./board#drafts).

## Preview and save {#preview-and-save}

Open a task's preview with **Open full screen** in the details toolbar. An epic's preview opens from **Open full screen** at the right of the epic label on the epic tab of a task, or from the pencil button (**Edit epic**) in an epic's details. Archived tasks open in the same preview, read-only, with the reason **Read-only because it is archived.**

The preview opens with the title shown as **Task preview** or **Epic preview**, and its **Close** button is enabled. Opening it changes nothing: the task or epic is not made a draft, and its history does not change. While you have made no change, the preview follows the latest content, including changes from agents and other browsers. The bottom left shows when it was last updated.

Your first change to a task's title, description, conditions, or images, or to an epic's name, color, details, images, or task order, does three things:

- The task or epic becomes a draft, and the **Draft** chip appears in the header.
- The bottom left says **You have unsaved changes.** and **Agents can't change this task until you save.** For an epic, the last sentence says **Agents can't change this epic until you save.**
- **Save** becomes enabled, and the preview stops following updates.

**Save** writes your changes and releases the draft in one step. If the item was already a draft before you opened the preview, it stays a draft. You can also save with Cmd+S on macOS or Ctrl+S; the keys do nothing while **Save** is disabled. While the save waits for a response, **Save** keeps its name and place, shows a spinner before its name, and cannot be pressed again, and the bottom left says **Saving…**.

To drop your changes, choose **Cancel** and then **Discard and close**. The text returns to the saved version and the draft is released. A draft that was already there before you opened the preview stays. If you type the original text back, the item stays a draft until you close the preview.

The preview cannot save in these cases. Your text stays, and the bottom left says why:

- The task started running after your first change. The agent may now be working on it.
- The task or epic changed while the preview was open, so saving would overwrite the newer content. Choose **Cancel** and then **Discard and close**, and open the preview again to see the latest content.

A running task opens read-only, with a **Running** chip and the reason **Read-only while an agent is working.** Its fields and image attachments are disabled. When the agent stops, the preview becomes editable again. If a save fails because of a connection error, the dialog keeps your text and you can try again.

## Ask AI

Choose **Ask AI** in the board header to open the request form. On a phone, **Ask** in the middle of the bottom bar opens the same form as a bottom sheet. Write what you want done, attach images if they help, and choose **Send request**.

The form is laid out like a chat input. The only text on top is the title, with a close button at its right. Below it, a plain text field fills the form, and a toolbar sits at the bottom: **Image**, **Card**, and the agent on the left, in that order, and **Send request** with an up arrow on the right. For a request with no card, the agent is the one that plans it; for a request to a card, it is the card's own agent (see below). When the form is narrow, as on a phone, the controls on the left share the width left of **Send request** equally, each with its icon above its label. **Send request** is disabled until you have typed text or attached an image. Attached images appear above the toolbar as small thumbnails, each with a small × to remove it; select a thumbnail to see it larger. On a phone the thumbnails are about 88 px square and the × has a 44 px tap area. To leave without sending, use the close button at the top right, press Escape, or click outside the form. If you have typed text or attached an image, the form asks **Discard changes?** first; **Keep editing** returns to the form, and an empty form closes at once. On a phone, the same form is a bottom sheet, and its toolbar stays above the on-screen keyboard while you type. The sheet looks the same with the keyboard open, but it grows to fill the visible area from just under the status bar down to the keyboard, covering the board's header, so the field gets all the extra height. The area under the sheet, where Safari shows its address bar and form bar, is filled with the sheet's color.

![The Ask AI dialog with a request, an attached image above the toolbar, and the Image and Send request buttons](../../images/guide/ask-ai.png){.screenshot}

## Choose the card a request is for

Choose **Card**, right of **Image**, to send the request to one card of the project, or leave it unchosen. On the board the picker opens as a popover above the button; on a phone it opens as a second bottom sheet over the form. Both hold the same picker: a search field that filters by card number and title, and a list of the project's cards. Each row shows the `#` number, the title, the avatar of the agent the card is assigned to, and its status. Choose a row to pick the card. The picker closes, and the card's number and title appear on a row above the toolbar. The **Card** button keeps its label; choose it again to pick another card. Right of it, the agent button shows the card's agent (see below). To remove the card again, use the × on the card's row above the toolbar.

- A card in the Backlog, Todo, or Done shows only its lane. A card in Doing shows only the agent's status: **Running**, **Paused**, **Awaiting answer**, or **Idle**. The lane is not shown for it.
- A Done card is listed so you can see it, but it cannot be chosen, and its row says why.
- The list shows Doing first, then Todo, the Backlog, and Done. There is no filter by agent.

The card you choose appears above the toolbar, with one line that says what a send will do:

| Card | What the line says | What happens |
| --- | --- | --- |
| None | Starts a planning session | The request is saved and its planning session starts at once. The agent asks its questions and puts an epic and its tasks in the Backlog. When it asks, the session ends and frees its slot until you answer; your answer resumes it. |
| Backlog or Todo | Saved on the card; the planning agent revises the card to follow it | The request is saved as a note on the card, and the board starts the planning agent, which revises the card to follow it. The card's own agent is not started. |
| Doing, Running | Delivered to the running session after its next tool call | The note reaches the session that is working on the card. |
| Doing, Paused or Idle | Resumes the saved session with this note | The agent's saved session starts again with your note. With no saved session, the board starts the card's agent with it. |
| Doing, Awaiting answer | Recorded as the answer to the open question | The text is recorded as your answer to the card's open question. The question is shown small and read-only above the line, so you can write with it in view, and the send button reads **Send answer**. |

How each kind of note reaches the agent, and how you see that it did, is in [Notes](../delegate/agents#notes). Two states offer a choice, drawn as two cells of the same size just above the line:

- **Running.** **Send note** delivers your text to the running session. **Stop the run** stops the run and then delivers the text; the session is kept, so the card is paused and you can resume it. The line then reads "Stops the run; the session is kept so you can resume it", and the send button reads **Stop and send**. The history of the card records that the run was stopped.
- **Awaiting answer.** **Answer the question** records the text as the answer. **Send a different request** withdraws the open question instead and keeps your text as a note on the card; the line then reads "Withdraws the open question and keeps this as a note on the card", and the send button reads **Send request**.

With no card, two cells of the same size sit just above the line, and **Plan only** is chosen by default. The line keeps the room of two lines for either choice, so switching between them moves nothing below it:

- **Plan only.** The planning session registers the epic and its tasks in the Backlog and ends, as described in the table. You decide what goes to Todo.
- **Go on to implementation.** The line then reads "Plans it; a small request goes on to implementation, a larger one stops in the Backlog". If one small card does the whole request, the planning session creates only that card, in Todo and assigned to the AI, and the board starts it the way **Run now** does. If the request needs more than one card, the session stops at the Backlog as in **Plan only**, and the request says why.

The choice is only for a request with no card. Choosing a card replaces it, because a note to a card is not planned.

In the toolbar, right of **Card**, a button shows the agent that will plan the request, with its tool, and it starts on the first agent with the planning role. In a narrow form it shows the agent's name without the tool, and a long name is shortened. Select the button to open a drawer of the agents that have a tool (a dialog on the PC, a bottom sheet on a phone) and choose another one; the drawer closes and the button shows your choice. When you choose a card, the button shows that card's agent instead, because a note goes to the card's own agent; a card with no agent shows **AI**, as the board does. Selecting the button then opens no drawer: a notice at the top of the screen says "The card already has an agent, so it can't be changed here." Choosing another card shows that card's agent, and removing the card brings back the planning agent and its drawer.

Open the request in **Your requests** to follow it. For a request that goes on to implementation, its detail lists the steps: whether the planning session is running or has ended, the card it made, and whether that card's run is queued, running, or finished, or ended with an error. When the board starts no card, the last line gives the reason, such as "The plan has several cards; sent to Backlog." The card appears on the board like any other, so its run can be followed and stopped there.

The detail of a request that started a planning session also has **Open the agent's log**. It opens the same log as a card's run, with the conversation and the tool calls, and follows the planning session while it works. It stays readable after the session ended. The bar under the log is the same as under a card's log:

- **While the plan works**, you can send a note to steer it, or stop it. A note reaches the session at once when it takes messages while it works. Otherwise the board interrupts the session and resumes it with your note.
- **After it stopped or ended**, one button resumes it, with a choice of agent: the same agent resumes its session, and another agent starts a new session with the earlier logs (see [Resume a stopped run with another agent](../delegate/agents.md#resume-with-another-agent)). The cards the plan made before stay.

When the planning stopped without a plan, the detail also says why: you stopped it, the agent reached its usage limit or needs to be signed in, it failed, or it recorded nothing for a while. Resuming it starts the plan again, and the request shows the planning as running until the new run ends.

A planning session can also end without a card because it asked you a question. The request then shows **Awaiting answer**, not **Not planned**, and its detail has **Open question Q-12** (with the question's own ID) for each question still open; it opens the question in the same window. Answer it, and the board resumes the planning session with your answer: the request shows the planning as running again. In the agent's log, the bar under the log says the plan waits for your answer instead of showing a stop reason, and shows why an answer could not resume the plan yet when that happens. You can still resume the session from the bar yourself.

The agent's drawer lists the agents that have a tool and starts on the planning default, the first agent with the planning role, marked "(default)". Leave it there to plan with the default; the cards the plan makes then go to the first agent with the execution role, as any new card does. Choose another agent to have that agent plan the request, and the cards the plan makes are given to it when the plan ends. On a phone, the agent stays in the toolbar while the keyboard is up.

If no agent has the planning role, the menu says so and **Send request** stays off until you choose an agent. If the default has no tool, the menu says so too; choose another agent, or set its tool. If no agent has a tool, the menu is replaced by a line that points to **Settings** > **Agents**, where you give an agent a tool and the planning role. If the agent cannot start, the form stays open with the reason and keeps your text and picture. If the planning agent is at its session limit, the board saves the request and queues the plan. Open the request to see the agent’s name and limit.

A request to a card has no **Agent** menu: the button shows the card's agent, and the request goes to it. To give the card another agent, change it on the card (see [Assign a card to an agent](./board.md#assign-a-card-to-an-agent)).

Open a request you sent for a card in **Your requests** to see how far it has come: a line under it says whether the note was delivered to the card's session and whether the session acknowledged it.

Everything in the picker works from the keyboard. Tab reaches the button, the search field, and each row; Enter picks a row. Escape closes only the picker and returns the focus to the button, with the form and its text unchanged.

The request is a message to the agents, not a task. It is not linked to any task or epic, so the form has no epic picker. A request with no card starts a planning session, which turns it into a plan in the Backlog for you to review and send to Todo (or, with **Go on to implementation**, into one card that runs). A request to a card is a note that the card keeps in its inbox. Until an agent receives it, the request counts under **Your requests** in the band above the lanes, and the list shows it as **Waiting to be picked up**. You can withdraw a request before an agent receives it.

The text field is plain text, without headings or lists to format. The text is required, up to 20,000 characters, so an image alone enables **Send request** but the form then asks for text. Images use the same PNG, JPEG, WebP, and GIF limits as task attachments. Choose **Image**, paste an image into the text, or drop one onto the form; the images are sent with the request. While the request is being sent, the send button swaps its icon for a spinner while keeping its label and position, and cannot be pressed again. If sending fails, the spinner clears and the form keeps your text and images so you can try again.

## Add images

In the browser editor, select, drop, or paste an image, then insert it into the text. Images can be PNG, JPEG, WebP, or GIF, up to 10 MiB each, with at most 20 per task and 50 MiB in total.

From the command line:

```sh
agboard --project "My project" attachment add 1 --file diagram.png --actor ai
agboard --project "My project" attachment ls 1 --json
agboard --project "My project" attachment get 1 "<attachment-id>" --output diagram-copy.png
```

Images are referenced in the Markdown as `attachment:<attachment-id>`, and the image bytes stay in local files. Snapshots include the image metadata; the progress table and hooks leave it out. `attachment get` never overwrites an existing output file.

## Planned versions {#planned-versions}

On the PC board, a task's planned version is edited in its preview dialog (**Open full screen** in the task's details). The **Planned version** field is in the right column, under the epic. It shows the task's version; choosing it opens the same kind of chooser as the agents (a dialog on the PC, a bottom sheet on a phone), whose list holds the project's versions, newest first, and **Unplanned**. The project's release version is one of the versions, marked with a star; choosing it saves its name on the task.

A card that enters Todo without a planned version is planned for the project's release version of that moment. This happens when you send one card or a selection of cards from the Backlog, when you send an epic, when you move a card back to Todo from another lane, and when you create a card straight in Todo without choosing a version. The card's history records the change, and the card keeps that version name when the release version changes later. A card that already has a version keeps it. When the project has no release version, the card enters Todo unplanned. Creating a card in the Backlog, or moving it to any other lane, never plans it.

Only this task changes; the project's release version stays as it is. The choice is saved with the dialog's **Save**, which is enabled when only this field changed. It does not make the task a draft. The field cannot be changed while an agent is working on the task; on an archived task it can. On the phone, the plan is changed from the tag in the task's details; see [Planned versions on the board](./board#planned-versions).

The save carries the planned version the field showed. If the task was planned differently in the meantime, for example from the CLI, nothing is overwritten: the field says that another change set the version first, the board is read again, and your choice is not saved. Choose again and save to replace it.

### Set the release version {#release-version}

The project's release version is changed with the version button in the header, right of the project's name, and changes no task. Choose a version in the list, then choose **Make the shown vX the release version** at the bottom of the menu. Choosing a version in the list only filters the board; it does not change the release version. To add a version, type it in the top row and choose the check button; adding does not make it the release version. The list shows the newest version first, under **All**. The phone's version button does the same from the bottom of its sheet. See [Planned versions on the board](./board#planned-versions).

## Edit the files directly

You can edit a task's `TASK.md` and an epic's `EPIC.md` as plain files. The board picks up changes. Backlog and Todo accept direct edits. For Doing and Done, changing the list of acceptance condition numbers or texts records a history entry and asks you to review the change in the task details. Automatic completion waits for your confirmation. Edits to the body, other metadata, and checkbox states can take effect without review.

To find the project's folder, use the following command.

```sh
agboard --project "My project" workspace --json
```

The result contains `folder` (the project's absolute path), `projectId`, `readme`, `tasks`, and `epics`. Read the project's `README.md` first. Write a temporary file in the same folder and rename it over the original, so that the board never reads a half-written file. Use the CLI for metadata and status changes; never edit `epic.json` or the lock files (a task's state is in the board's database, not in a file), and never delete task or epic folders by hand. Keep personal absolute paths out of shared files.

The required structure of these files is in [Markdown file format](../reference/file-format).

## Next

- [Markdown file format](../reference/file-format): frontmatter, history, and automatic Done.
- [CLI reference](../reference/cli): every command.
