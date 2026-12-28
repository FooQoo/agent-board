---
title: Remote access
---

# Remote access

Remote access opens the board from another device when you are away from your desk, most often a phone. Use it to check progress, to move and archive tasks, and to see on the [Lamp](./lamp) which agent chats are waiting for you. This page explains what the phone screen shows, how to connect it through Tailscale, how to use the board as a Home Screen app with notifications, and how to check that it works.

## What the monitor shows

The monitor shows one project at a time. The address names it (`?project=`), and the project switcher in the header lists every project, as on the PC. The screen shows one lane at a time, Todo, Doing, or Done, and you move between them as described in [Switch lanes](#switch-lanes). A card shows its number, title, state, and the time of its last change; it does not repeat the project name, which the header already shows. Tasks in Doing show the run state their agent reported inline.

A bar at the bottom of the screen holds the main places, left to right: **Board**, **Lamp**, **Archive**, and **Settings**. It stays clear of the home indicator. **Board** shows the lanes.

- **Lamp** shows the [Lamp](./lamp): one card for each Claude Code or Codex chat on the PC, colored by whether it is working, waiting for you, or done. When a card is yellow, go back to that chat on the PC to answer it.
- **Archive** and **Settings** open a drawer that slides up over the board, and **Board** closes it. They are described under [Review and restore archived tasks](#review-and-restore-archived-tasks) and in [Open it on the phone](#open-it-on-the-phone). Archiving every done task starts from the Done lane; see [Archive done tasks](#archive-done-tasks).

Backlog plans have their own **Backlog** tab with its count, before Todo. You send a plan to Todo here, or tell the agent in the chat to start it: choose **Select cards** at the bottom of the Backlog lane (or swipe a card left), pick the cards, and choose **Send to Todo (N)** (see [Backlog plans](./board#backlog-plans)).

![Remote access showing the Doing lane with its tab bar, the bottom bar, and three tasks](../../images/mobile-cards.png){.screenshot--narrow}

### Switch lanes

The tabs under the header are named **Todo**, **Doing**, and **Done**, and each shows how many tasks its lane holds. Tap a tab to show that lane. You can also swipe sideways anywhere on the lane, including from a task you have not chosen, to move to the lane beside it. A swipe past Todo or Done stays where it is. Each lane scrolls on its own, and a vertical scroll never changes the lane.

### Move or archive a task

Moving and archiving start from a task you have chosen, so a stray swipe does not change anything.

1. Press and hold a task until it shows an outline. That chooses it.
2. Swipe the chosen task sideways. A swipe to the left shows a button for the next lane and the red **Archive** button with a trash can icon. A swipe to the right shows a button for the previous lane. The task narrows beside the buttons, so its number, title, and labels stay in view. Pressing a lane button moves the task at once: it shows in the new lane before the server answers, and goes back with a notice if the move is refused. The same press that chose the task can continue into the swipe. Each lane button shows the icon of its lane; a screen reader reads it as, for example, **Move #3 to Doing**.
3. Tap a button. A lane button moves the task at once, with no confirmation, and the history records a generated reason. If the task was moved meanwhile, it is not moved and a short notice names the lane it is in now. The archive button opens **Archive task**, where you choose **Archive**; **Cancel** leaves the task where it was.

![Remote access with a chosen task slid open, showing its move and archive buttons](../../images/mobile-swipe.png){.screenshot--narrow}

Swipe the task back, or tap anywhere outside it, to close the buttons without a change. A swipe never deletes a task. Archived tasks can be restored, and permanent deletion is only available from the archive screen of a wider window, as on the PC.

### Review and restore archived tasks

**Archive** in the bottom bar opens **Archived tasks** as a drawer, newest first. Each task is drawn with the same card as in the lanes. Under it, the lane it returns to and the date it was archived. The drawer loads 50 tasks at a time and reads the next page as you scroll to the end of the list; a note under the last task says the list is complete, and a failed page shows a **Retry** button.

To restore a task, swipe its card to the left. A **Restore** button appears on the right at once, with no need to choose the card first; press it and the task leaves the list and returns to the lane it was archived from, as Idle. It goes to the end of that lane. A tap outside the open card, or a tap on it, closes the button. A tap on a closed card does nothing. With a keyboard, focus a card and press Enter or the left arrow to open **Restore** and move focus to it; the right arrow closes it. If the restore fails, the row stays and the drawer says so.

### Archive done tasks

On the Done lane, swipe left past the last card, or choose **Select and archive** after the last Done card, to start the selection with every done card picked. While you swipe, the lane follows your finger and an archive icon appears on the right, as the buttons of a card do; swipe far enough and let go to start it, or let go sooner and the lane springs back. A short drawer rises from the bottom with **Cancel** and **Archive (N)**, in two buttons of the same size. Tap a card to unpick it, and choose **Archive (N)** to archive only the picked cards. Neither the swipe nor the button appears while no task is done. See [Archive](./board#archive) for the details.

### Switch sheets from the bottom bar

The bottom bar stays in front while a drawer is open, and the drawer's background continues to the bottom edge of the screen behind it. The drawer's content stops just above the bar, so nothing in it is hidden.

Only one drawer stays open at a time. Choose another item in the bottom bar to close the open drawer, including a task detail drawer, a sheet opened from **Settings** (such as **Color theme** or **Notifications**), or a confirmation, and open the chosen one instead. Choose **Board**, tap the close button, or drag the handle down to close the active drawer and return directly to the board; closing a drawer never reopens the drawer that was open before it.

While the on-screen keyboard is open, the bar is hidden, with or without a drawer, and the drawer sits on the keyboard with no empty strip above it. The bar returns when the keyboard closes.

### Read a task

Tapping a task opens a bottom drawer with **Body**, **Conditions**, **Results**, **History**, and **Epic** tabs. Its header is laid out as on the PC (see [Read a task](./board#read-a-task)): the task number and the epic label in the first row, then the title, then the state, with a person icon for a task you own. Tapping the epic label opens the **Epic** tab. The drawer slides up from the bottom, follows a downward drag of its top area (the handle and header, not the close button), and closes when dismissed; each tab's content scrolls independently. The Conditions tab shows only the task's own conditions; epic reference conditions remain in the epic details. The Epic tab shows the epic details without repeating the label or title already shown in the drawer and body. The monitor can check and uncheck a task's acceptance conditions in the Conditions tab (they work as on the board; see [The board](./board#read-a-task)), and change the language and color theme. Through the passcode you can also do what the PC board does, as described in [Use the whole board through the address](#use-the-whole-board-through-the-address). The connection settings stay on the PC.

![Remote access with a task drawer open on the Conditions tab, showing the tabs](../../images/mobile.png){.screenshot--narrow}

The **Results** tab lists what an agent delivered for you to look at, newest first, with each summary, image, and link text. See [Read a result](./board#read-a-result).

### Open a result from a link {#open-a-result-from-a-link}

A link to one result has the form `https://<host>/?project=<ProjectId>&task=<id>&result=<version>`, where `<host>` is the address of the connection. Opening it on the phone asks for the passcode first, if you have no live session, and keeps the whole address while it does. After the passcode, the board opens that project, then that task's drawer on the **Results** tab, scrolled to the result and highlighted. It does not matter which project was on the screen before. Closing the drawer takes the task and result out of the address, so the board stays where you left it. An address with a task or version that is not a positive number opens the plain board.

Another form opens a task from a notification: `https://<host>/?project=<ProjectId>&task=<id>&tab=history` opens the task's drawer on the **History** tab (on the PC board, the card with its History tab).

Horizontal swipes move the tab content and underline together. Gestures inside the tab content stay within that area; drag the handle or header to dismiss the drawer. Opening a task reads its text, conditions, history, and epic once, so switching tabs does not wait for a read. If a read fails, use the retry button in that tab.

The monitor updates itself when the PC saves a change. To read the latest data at once, pull the lane on screen down from its top. The cards follow your finger and the hint reads **Pull to refresh**; once you have pulled far enough it changes to **Release to refresh**, and lifting your finger then reads the data again while the lane shows a spinner (read as "Updating…" by a screen reader). A short pull, a sideways swipe, and a lane that is scrolled down do nothing. The page keeps the last data it has while it reads again. The phone screen has no refresh button.

The page and the data responses are never cached. The browser keeps the scripts and styles, so later visits download only the page and the data. The monitor has no offline snapshot cache or service worker.

After you update the plugin and the server restarts with the new version, an open monitor reloads itself to show the new UI. If a task drawer is open, it waits until you close the drawer. When disconnected, the page reports the connection state.

## Before you start

Agent Board reaches your phone through Tailscale. The board is served on the `ts.net` address of this PC, which only devices on your own Tailscale network can reach, behind the passcode. The PC's own address of the board stays on `127.0.0.1`. Never expose the board to the public Internet and never use router port forwarding.

You need:

- The Tailscale app on the PC and on the phone, signed in to the same network.
- MagicDNS and HTTPS certificates turned on for that network in the Tailscale admin console.

If Tailscale is not installed, install either the Tailscale Mac app (`brew install --cask tailscale-app`, the App Store, or tailscale.com) or the Homebrew command-line tool (`brew install tailscale`, then `sudo brew services start tailscale`); the two cannot be used together. Then sign in, using the app or `tailscale up`, and turn on MagicDNS and HTTPS Certificates at <https://login.tailscale.com/admin/dns>.

The phone must have Tailscale turned on to open the address.

## How the passcode protects the monitor

The monitor is guarded by a 4-digit passcode, on top of Tailscale. Agent Board keeps no list of allowed accounts.

- Each time the connection starts, Agent Board makes a new passcode from the operating system's random source, from `0000` to `9999`. It is kept in memory only: it is not saved to a file, logged, or put in the monitor page.
- You see it on the PC only: in the **Remote connection** dialog, under **Enter the passcode**, and on the startup line of `agboard serve --monitor tailscale`.
- The phone opens the address, asks for the passcode, and shows nothing of the board until the passcode is right. The connection then lasts up to 12 hours, after which the phone asks for the passcode again, unless it is registered.
- After 5 wrong passcodes in a row, the monitor stops accepting any passcode, even the right one. Stop the connection and connect again (or restart `serve`) to get a new passcode and a fresh count.

Whoever enters the passcode can use the whole board for up to 12 hours, as on the PC: read every project, and add, edit, move, archive, and delete tasks and epics. Only the connection settings stay on the PC. Giving someone the passcode gives them that access.

A 4-digit passcode has only 10,000 possibilities, so it is weaker than signing in with an account. The 5-attempt limit, a new passcode at every start, and the fact that only devices on your Tailscale network reach the address make guessing hard. Still, treat the address and the passcode like a password pair:

- Do not share the address or the QR code in public places.
- Stop the connection when you are not using it.
- The `ts.net` address stays the same, so anyone on your Tailscale network who has seen it can find it again; the passcode, which changes at every start, is what protects the board from them.

A program that is already running on your PC can send requests straight to the monitor's local port without going through Tailscale. It still needs the passcode to read anything, but it can use up the 5 tries, which closes the monitor to the phone until you stop and connect again. Agent Board trusts the person who uses the PC, so it adds no further protection against this. Run the connection only on a PC you trust.

## Connect from the PC

1. Open the board, then open **Settings**. In **Remote connection**, choose **Connection settings**. The settings dialog closes and the **Remote connection** dialog opens with **Not connected**. Closing that dialog returns directly to the board without reopening Settings.
2. Check what **Check Tailscale** asks for: Tailscale signed in on this PC and on your phone, with MagicDNS and HTTPS certificates on.
3. Choose **Save and connect**.

While it connects, the dialog shows **Connecting to Tailscale…**. When it is ready, the dialog shows **Accepting connections**. **Scan the QR code** has the QR code and **Copy URL**, which copies the address. The address includes the project selected on the PC. To monitor another project, select it on the PC, then scan the new QR code or copy its URL again. **Enter the passcode** shows the 4-digit passcode. The QR code only carries the address: the phone still has to enter the passcode, and the PC does not ask you to approve a device.

The passcode is shown only while the connection is running. It is new every time the connection starts, so a stopped or failed connection has none.

If Tailscale is not installed, not signed in, or has no HTTPS certificates, the dialog says which and does not connect. It also does not connect when another program already serves HTTPS on this PC through Tailscale, so that program is never replaced; turn that one off first, for example with `tailscale serve --https=443 off`. The board on the PC keeps working either way.

To give someone the address and passcode while the connection is up, run `agboard --project "<name>" show remote`; it prints both on this PC only. See [Give the phone address and passcode](../reference/cli#give-the-phone-address-and-passcode). You can also ask your agent for the remote access URL; the plugin's `remote` skill (`/agboard:remote` in Claude Code) runs the same command and replies with both, and it never starts the connection. Sharing the passcode in a chat gives everyone who reads that chat access to the board until you stop the connection.

Whether the connection stays on is stored in Agent Board's internal area. You do not edit a file for it; to change it from a terminal, use `agboard setup remote` (see [Save the remote access settings](../reference/cli#save-the-remote-access-settings)). It checks Tailscale the same way and tells you what to do next, without blocking the save. The passcode is not stored anywhere.

## Open it on the phone

1. On the phone, with Tailscale on, open the URL or scan the QR code.
2. The page shows **Enter the passcode**. Type the 4-digit passcode shown on the PC and choose **Connect**. While the passcode is checked, **Connect** shows a spinner and cannot be pressed again.
3. The monitor opens, and this phone is now registered. The passcode is needed only this first time: when the 12-hour session ends, after you pause and resume the connection, or after the PC restarts, the phone opens the board again by itself. If the PC could not save the registration, the phone gets its session but is asked for the passcode next time. A phone that was never registered, or that you removed, is asked for the passcode.

An address without a project opens the board, and you choose the project with the project switcher in the header.

In the Home Screen app, the screen uses the whole display and keeps its header and bottom bar clear of the status bar and the home indicator, so nothing is hidden behind them: the header row, with the project name and the sync status, starts a small gap below the status bar or the Dynamic Island. On a wide screen of the Home Screen app, such as a landscape iPhone, the board keeps clear of the notch and the home indicator as well. In a Safari tab and on the PC the layout is unchanged.

## Use the whole board through the address

The address from the QR code, for example `https://….ts.net/?project=…`, opens the board itself: the same board as on the PC, with the screen chosen by the window width (below 768px you get the monitor described above). It asks for the same 4-digit passcode, shows nothing of the board until the passcode is right, and then lets you do what you can do on the PC board, such as editing, moving, and deleting tasks, reading the Lamp, and reading the project documents. The passcode lasts up to 12 hours and has the same limit of 5 wrong tries.

Two things stay on the PC even then: the **Remote connection** settings, and opening a project document in the PC's own application. A page opened through the address does not show **Remote connection** in **Settings**, even on a tablet wide enough for the PC layout. Anyone who has the address and the passcode can change your tasks, so keep both private.

The monitor opens in the language and color theme saved on the PC. If you change them on the phone, from **Settings** in the bottom bar, which opens as a drawer (the color theme is chosen in a second drawer that **Change** opens), the new choice is saved on the PC too, so the board and every other browser or phone show it. A change made on the PC appears on an open monitor at once.

Knowing the address is not enough to read the board. A wrong passcode is refused without saying how many tries are left. After 5 wrong passcodes in a row the page says **Too many wrong passcodes** and takes no more; stop the connection on the PC and connect again to get a new passcode. If the page says the connection is stopped, check the PC.

## Pause and resume

Choose **Pause connection** in the dialog to stop remote access. Until the connection has stopped, the button shows a spinner and the dialog's buttons cannot be pressed. The registered phones stay on this PC. No phone can read the board while it is paused, registered or not, and the connection stays off the next time Agent Board starts. To resume, choose **Save and connect** again: registered phones come back without the passcode, because the `ts.net` address stays the same, and a new passcode is made for phones that are not registered yet.

## Registered phones

When a phone has entered the passcode, the dialog shows **Registered phones (n)** next to the status. Choose it to see each phone by a short name such as **iPhone / Safari**, when it was registered, and when it was last used. It works while the connection is paused too.

Choose **Remove** to unregister a phone. It is signed out at once, even in the middle of a session, and has to enter the passcode again. Remove a phone you no longer use, and remove a phone that is lost or stolen right away: a registered phone can open the board without the passcode until you do. A phone is registered by its browser, so clearing the browser's data, or opening the address in another browser, registers it again with the passcode.

If the connection drops, for example because the PC slept or the network changed, the dialog shows **Reconnecting to Tailscale…**. If it does not come back, pause it and connect again.

When the connection was left on, it starts again the next time Agent Board starts.

## Use the board as a Home Screen app {#home-screen-app}

Adding the board's address to the phone's Home Screen gives it an icon of its own. It opens full screen, without the browser's address bar, like an app, and it is what lets the phone receive [notifications](#notifications). The phone must be registered first, so open the address in the phone's browser and enter the passcode as described in [Open it on the phone](#open-it-on-the-phone).

**iPhone (Safari)**

1. Open the board's address in Safari.
2. Tap Share, choose **Add to Home Screen**, and add it.
3. Open **Agent Board** from the Home Screen icon, not from Safari.

**Android (Chrome)**

1. Open the board's address in Chrome.
2. Open the Chrome menu and choose **Add to Home screen** (on some versions, **Install app**), then confirm.
3. Open **Agent Board** from the Home Screen icon.

The Home Screen app is the same board as in the browser, with the same address, passcode, and session. On an iPhone, a link to a web page, such as a result's link, opens in Safari rather than inside the app.

## Notifications in the app {#notifications}

::: info Public preview
This feature is in public preview. Its behavior and specifications may change. See [Feature stages](../feature-stages#notifications) for its current limitations.
:::

A phone that has the board on its Home Screen can receive notifications from it. No other notification app or account is needed.

### Turn them on

The first time the Home Screen app opens, a dialog asks **Turn on notifications?** Choose **Enable notifications** and allow notifications when the phone asks. Choose **Not now** to close it; the dialog is not shown again on this phone. It does not appear in a browser tab, or once notifications are allowed or blocked.

![The Home Screen app asking to turn on notifications](../../images/guide/push-prompt.png){.screenshot--narrow}

To turn them on later, open the settings, choose **Notification settings** on the **Notifications** row, then choose **Enable notifications** at the top of the dialog. In a browser tab on an iPhone, that control only explains that the board must be added to the Home Screen first.

### Choose what is sent {#notified-about}

**Notification settings** opens a dialog of its own, on the PC and in the phone layout; on a narrow screen it is a bottom sheet. The choices are saved on this PC, like the language and theme, and apply to the next notification. Changing them sends nothing by itself. Notifications are on by default, and at first results and the periodic summary are sent. Each of the three kinds can be switched off one by one. Below the kinds, **Summary interval** sets how often the board records a summary of the results (every 30 minutes, every hour, every 2 hours, every 4 hours, or off); the default is every hour. Each window ends on a round time of this PC's clock: every hour on the hour, every 2 hours at 00:00, 02:00, 04:00, and so on, and every 4 hours at 00:00, 04:00, 08:00, and so on. Starting or restarting the server does not shift them; the first summary comes at the next round time. A window without results records and sends nothing.

![Notifications dialog with the three kinds](../../images/guide/notification-settings.png){.screenshot}

- A **result** arrives as soon as the first viewable version is saved, even while the work is still in progress, and each later version arrives too. Tap it to open that version.
- A **history addition** arrives only when you switch it on. Tap it to open the card on its **History** tab.
- A **periodic summary** arrives when the board records the summary of an interval that had results. It names up to three of the results and counts the rest. Tap it to open the project's board.

A result or a history addition shows the card's title, with one short line under it: the first sentence of the result summary or the history entry, cut to 40 characters. When there is no such text, the line says what happened to the card, such as that a history entry was added. Tap the notification to read the whole text on the board.

If one change matches several of the kinds you chose, for example a result that also adds a history entry, you get one notification, and it opens the result. The same result is never shown twice on a phone, even if the board reads it again.

### Turn them off or remove the phone

To turn them off, choose **Turn off** in the same dialog. If you chose Don't Allow, the board keeps working; to allow notifications later, open the phone's own settings, choose Agent Board, and turn on Notifications. Removing the phone in the dialog on the PC (see [Registered phones](#registered-phones)) also stops its notifications, and they keep working after the PC restarts.

### When nothing is sent

Notifications carry a link, so they are sent only while the remote connection is up. If the connection is paused or the PC is off, nothing is sent for that time, and the board still shows everything. If the push service does not accept a notification, the board tries again a few times with growing pauses and then gives up; the result stays readable on the board either way. Notifications are encrypted from the PC to your phone; see [Security](../../dev/concepts/security.md) for what the push service can see.

## Start it from the command line

To start the connection with the server:

```sh
agboard serve --monitor tailscale
```

The command prints the phone address and the passcode with the local address, or in the `monitor` field with `--json`. The passcode changes each time the server starts. If the connection cannot start, `serve` stops with exit code 1. The other options are in the [CLI guide](../reference/cli).

When the computer sleeps or the server stops, the monitor is unavailable until the server and the connection run again. A server that an agent's command started keeps the saved connection and does not stop by itself while the phone is connected; stop the connection on the PC to let it stop.

## Check on a phone

On a tablet or phone, the page keeps the height it had before the software keyboard opened, so the lanes do not jump. While the keyboard is open, a dialog that is normally centered moves to the top of the visible area and shrinks to fit above the keyboard, in portrait and in landscape, so its title, the field you type in, and its buttons stay visible while the middle of the dialog scrolls. Responsive browser tests cover narrow viewports; the software keyboard needs a real-device check. Open the monitor in the phone's browser, open the version button's sheet, and type in its top row. Confirm that the keyboard leaves the field and its check button reachable. Also check scrolling in long Body, Conditions, and Epic tabs, horizontal tab swipes, and downward dismissal from the handle and header. Browser emulation alone does not verify Safari's keyboard behavior.

## Next

- [Lamp](./lamp): see which agent chats are waiting for you.
- [Troubleshooting](../operations/troubleshooting): the page does not load or does not update.
