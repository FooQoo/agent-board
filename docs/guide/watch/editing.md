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

- An agent reported the task as Running after your first change. It may now be working on it.
- The task or epic changed while the preview was open, so saving would overwrite the newer content. Choose **Cancel** and then **Discard and close**, and open the preview again to see the latest content.

A running task opens read-only, with a **Running** chip and the reason **Read-only while an agent is working.** Its fields and image attachments are disabled. When the agent reports another state, the preview becomes editable again. If a save fails because of a connection error, the dialog keeps your text and you can try again.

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

On the PC board, a task's planned version is edited in its preview dialog (**Open full screen** in the task's details). The **Planned version** field is in the right column, under the epic. It shows the task's version; choosing it opens a chooser (a dialog on the PC, a bottom sheet on a phone), whose list holds the project's versions, newest first, and **Unplanned**. The project's release version is one of the versions, marked with a star; choosing it saves its name on the task.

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

The result contains `folder` (the project's absolute path), `projectId`, `readme`, `tasks`, and `epics`. Read the project's `README.md` first. Write a temporary file in the same folder and rename it over the original, so that the board never reads a half-written file. Use the CLI for metadata and status changes; never edit the lock files (a task's and an epic's state is in the board's database, not in a file), and never delete task or epic folders by hand. Keep personal absolute paths out of shared files.

The required structure of these files is in [Markdown file format](../reference/file-format).

## Next

- [Markdown file format](../reference/file-format): frontmatter, history, and automatic Done.
- [CLI reference](../reference/cli): every command.
