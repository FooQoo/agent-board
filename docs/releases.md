# Release notes

What changed in each published version of Agent Board, newest first. The product was called Agent Project in v2.0.0. Each version also has a [GitHub Release](https://github.com/FooQoo/agent-board/releases) with its downloads.

## v4.0.0

Agent Board v4.0.0 comes only as a Claude Code and Codex plugin, keeps the board to task management, and adds Lamp, a screen that shows what your agent chats are doing.

### Changes

**Install as a plugin**

- **The plugin is the only install.** Add the marketplace and install `agboard@agboard` in Claude Code or Codex. There is no Homebrew formula and no archive to put on your `PATH` by hand.
- **The program updates itself.** At the first session, the plugin downloads the newest `agboard` release for your computer, checks it against `SHA256SUMS`, and keeps it in `~/.local/share/agboard` (`%LOCALAPPDATA%\agboard` on Windows). After that, a new session looks for a newer release at most once a day. A release that has no build for your computer, or that fails its checksum, leaves the installed version in place.
- **Agents run `agboard` through the plugin.** Hooks and Skills call the plugin's launcher, so `agboard` does not need to be on your `PATH`. In Codex, a session start writes a rule that lets the agent run the plugin's `agboard` commands without asking, from the next session on.
- **Open the board from the chat.** The new `board` Skill (`/agboard:board`, `$board` in Codex) opens or stops the board, shows the link for your phone, and lets the agents edit the board's shared files.
- **Linux on ARM64.** Each release now carries a Linux ARM64 archive next to the x86-64 one. Linux still needs glibc 2.35 or later.

**Lamp**

- **See your agent chats at a glance.** Lamp shows every Claude Code and Codex chat on the computer: yellow when it waits for you, dark blue while it works, and green when it is done. Open it from the header menu on the PC, or from **Lamp** in the phone's bottom bar (**Board | Lamp | Archive | Settings**). Lamp only watches; it never starts, stops, or answers a chat.

**Planned tasks and inventory**

- **Register a settled plan in one step.** `agboard add --batch <file>` adds the planned tasks, with their acceptance conditions, in one call.
- **Take stock of many tasks at once.** `agboard inventory <file>` applies lane moves, text edits, planned versions, and work notes to many tasks in one call.
- **The agent is reminded to take stock.** While tasks are in Doing, the plugin's hook asks the agent to take stock of them at most once every 30 minutes per project.

### Fixes

- On the phone, the bottom bar no longer stays hidden after you enter the remote passcode.

### Breaking changes

- **Homebrew and manual installs are gone.** The `fooqoo/tap/agboard` formula no longer gets new versions. Install and update Agent Board through the plugin.
- **`agboard update` is removed, and `agboard setup` no longer installs the plugin.** `setup` now only lets the agents use the shared folder; `agboard setup remote` is unchanged.
- **The board no longer runs agents.** Starting, watching, and stopping agent runs from the board are removed, along with the orchestrate Skill and the Stop hook.
- **Questions, decision requests, and messages are removed** from the screens, the CLI, and the API, along with the questions notification. Stored data that has them still loads; they are ignored.
- **Remote access uses Tailscale only.** The ngrok connection is removed. The 4-digit passcode and device registration stay.
- **Ask AI, sleep mode, and the first-run guide are removed.**

### Required update steps

1. Stop the running board, and remove the program you installed before. On macOS:

   ```sh
   agboard stop
   brew uninstall fooqoo/tap/agboard
   ```

   On Windows and Linux, stop the board and delete the `agboard` you put on your `PATH`.

2. Update the plugin. In Claude Code:

   ```sh
   claude plugin marketplace update agboard
   claude plugin update agboard@agboard
   ```

   In Codex, run `codex plugin marketplace upgrade agboard` and `codex plugin add agboard@agboard`, then trust the updated hooks again with `/hooks`.

3. Start a new session. It downloads v4.0.0. Your projects and tasks stay in the same data folder.

## v3.4.0

Agent Board v3.4.0 fixes a run log that could show the notes of an earlier, unrelated run.

### Changes

None.

### Fixes

- A card's run log no longer shows notes left by an earlier, unrelated run, such as the permission note of a planning session, when a start fails and the run waits for its retry. Each new attempt now starts with an empty log.

### Breaking changes

None.

### Required update steps

Upgrade with Homebrew and restart the board:

```sh
agboard stop
brew upgrade fooqoo/tap/agboard
agboard serve
```

On Windows and Linux, download the archive from the release, check its SHA-256, and put `agboard` on your `PATH`.

`agboard update` is not needed for this release. The hook commands are unchanged, and the plugin updates itself at the next agent session.

## v3.3.0

Agent Board v3.3.0 keeps the board's state in a database, brings Agent Board to Windows and Linux, lets an orchestrator chat start an epic's run, and gives an agent's plans and runs their own slots.

### Changes

**Windows and Linux**

- **Install on Windows and Linux.** Each GitHub Release now carries a Windows x86-64 ZIP and a Linux x86_64 archive next to the two macOS archives, all listed in `SHA256SUMS`. Download the file from the official release, check its SHA-256, unpack it, and add `agboard` to your `PATH`. Linux needs glibc 2.35 or later; ARM64 is not supported on either system. Homebrew on macOS is unchanged.
- **The board, the CLI, and agents run on Windows.** `agboard setup` and `agboard update` find the native `claude.exe` and the npm `claude.cmd` and `codex.cmd`, the hook works, and stopping a run ends the agent's whole process tree, including tools whose parent has already exited.
- **The Windows build is not signed.** Windows may show a SmartScreen warning; the install guide says how to proceed after you confirm the source and the checksum. A Codex run on Windows is held to the allow-list, and its run log says why.

**Agents and orchestration**

- **Start an epic's run from an orchestrator chat.** `agboard orchestrate run-epic <EPIC>` starts a planned epic's run with the same checks as the **Run epic** button. When the run cannot start, it says why and changes nothing.
- **Plans and runs have separate slots.** An agent's **Concurrent sessions** now applies to Ask AI plans and to card runs separately: with 3, an agent runs 3 plans and 3 runs at once, so plans no longer hold back card runs or the other way round.

**Planned versions**

- **A card entering Todo is planned for the release version.** A card without a planned version that is sent or moved to Todo, or created straight in Todo, gets the project's release version of that moment, and its history records it. A card that already has a version keeps it, `agboard add --unplanned` keeps a new card unplanned, and with no release version set the card stays unplanned. Changing the release version later does not change cards already planned.

**The screen**

- **Buttons keep their names while they wait.** A button waiting for a response keeps its name and place and shows the shared spinner, instead of changing to "Saving…" or "Sending…".
- **The planned version on the phone.** In the phone's card details, the planned version shows as the same bare tag as on the card, on its own row just above the tabs. Tapping it still opens the planned-version sheet.

### Fixes

- When two Ask AI plans run at the same time in one project, each request shows only the cards and epic its own plan created, and a request that goes on to implementation starts its own card.
- Answering a plan's questions no longer leaves the plan waiting forever when an earlier attempt to continue it failed to start.
- When automatic recovery gives up, the "How should it continue?" question is raised once for each stop, and answering it always acts on the card.
- A note sent from the run log shows as one bubble, instead of briefly showing twice.
- A screen no longer keeps an old state when a change arrives while it is being read. For example, the run log of a run that ended with its acceptance conditions unmet now always says why it stopped.

### Breaking changes

- **The board's state now lives in the database.** The state of tasks, epics, and messages, each project's agents and connections, folder registrations, providers, and the app's settings are kept in `agboard.db` instead of JSON files and `QA.md`. `TASK.md`, `EPIC.md`, images, attachments, and project docs stay files. Data written by earlier versions is not moved into the database, so a board from v3.2.0 or earlier does not carry its state over.
- **Back up the database together with `shared/`.** A backup of `shared/` alone is incomplete. Stop the server with `agboard stop`, then copy `agboard.db`, `agboard.db.objects/`, and `shared/` together.
- **Keep the data folder on a local disk.** Sharing it through a sync tool such as Dropbox or iCloud Drive, or keeping it on a network drive, is not supported. Use remote access to see the board from another device.

### Required update steps

Upgrade with Homebrew and restart the board:

```sh
agboard stop
brew upgrade fooqoo/tap/agboard
agboard serve
```

On Windows and Linux, download the archive from the release, check its SHA-256, and put `agboard` on your `PATH`.

`agboard update` is not needed for this release. The hook commands are unchanged, and the plugin updates itself at the next agent session.

## v3.2.0

Agent Board v3.2.0 adds a public preview that writes the current spec of a feature from its code, and makes notes and answers reach the agent without a person starting it again.

### Changes

**Current spec from code (public preview)**

- **Write the current spec of one feature.** In a Claude Code or Codex chat, call `/reverse-spec` (`$reverse-spec` in Codex) or ask to write the current spec of a feature. The agent first shows what it will read with `agboard spec scope`, then reads one commit and writes a draft whose every statement points to the lines it rests on and says whether it was confirmed. `agboard spec check` verifies the draft against the code.
- **Review and save in the chat.** After you review the draft in the chat and say so, `agboard spec save` saves it as the feature's `SPEC.md` in the project's Docs. A draft with problems, or a spec edited by someone else during the review, is not saved.
- **Compare a saved spec with the code now.** `agboard spec diff` tells which statements of a saved spec still hold, moved, changed, or were removed since the commit it was read at, and lists new entry files and tests.
- This feature is a public preview. Its commands, skill, and output may change in a later release.

**Notes and answers**

- **A note to a card that is not running starts an agent.** A card that has not run yet gets its planning agent, which revises the card's plan to follow the note and does not start the work. A card that ran before resumes its agent. When nothing can start, the note shows why, and the card's history records the same reason.
- **Answers continue card and epic runs.** When you answer a question that a card's or an epic's run asked, the run takes the answer and continues, whether it is still running, paused, or ended. Before, the card stayed paused unless the agent was still waiting.
- **Every note you send shows in the execution log**, including notes to a plan's or an epic's run and notes that resume or start a run. This made notes to Codex and Antigravity runs visible.

**The screen**

- **Easier-to-read text.** The light theme's muted text (dates, counters, hints) is darker and reads at 4.5:1 or more on every surface.
- **Card details.** The header's spacing and its choosers are the same on the PC and the phone. On the phone, choosing a planned version closes the card details.
- **The first agent.** Settings > Agents registers the first agent with Add agent; the separate set-up button is gone.
- **Epic editor on a portrait tablet.** The progress column moves under the details so the details keep a readable width.

### Fixes

- A planning session no longer fails again and again while you answer its questions one by one, and a plan whose saved session is gone retries in a new session that keeps the earlier work.
- The planning session for a request no longer receives the board's hook reminders meant for card runs.
- On the phone, a Backlog card swiped after a long press keeps its content in view.
- On the phone, the epic check in the Backlog selection stays above the selection drawer.
- On the phone, the first-run guide's explanation no longer covers the bottom bar or an open sheet.
- "Add to Home Screen" on a phone uses the board's name and icon; the page's security policy had blocked its manifest.
- Opening a card of an epic no longer shows Run epic for a moment before the execution log.

### Breaking changes

None.

### Required update steps

Upgrade with Homebrew and restart the board:

```sh
agboard stop
brew upgrade fooqoo/tap/agboard
agboard serve
```

`agboard update` is not needed for this release. The hook commands are unchanged, and the plugin updates itself at the next agent session and brings the new `reverse-spec` skill.

## v3.1.0

Agent Board v3.1.0 shows what each run used, lets an ordinary chat report its work to a card, and keeps the cards of a planned epic in the epic's run.

### Changes

**Seeing what runs use**

- **Token usage of cards, epics, and runs.** The History tab of a card shows its total tokens, the cost when the provider reported one, and a breakdown per run. The Epic tab and the epic's progress panel show the epic's total, and each run in the execution log shows its own. `agboard ls --json` and `agboard show` include the usage too. No cost is ever estimated; a run that reported nothing reads "Not recorded".

**Work done off the board**

- **Report a chat's work to a card.** In a Claude Code or Codex chat you opened yourself, ask in one sentence to report the work to a card, or call `/return` (`$return` in Codex). The chat saves one report on the card with `agboard result return <id>` and asks you only when the card or the request is unclear. With `--final` the report becomes the card's final result when every condition is met, and the card then moves to Done as usual.

**Epics**

- **A planned epic's cards run in the epic's run.** Run now, a note, an answer, and the automatic recovery no longer start such a card on its own. An orchestrator chat can still run one card alone with `agboard orchestrate run <id> --force` when you ask for it.
- **BUG and ENHANCEMENT run card by card.** Their cards show Run now and their own execution log, and never wait for another card of the epic. The two epics can no longer be deleted; their names and colors still change.

**Orchestrator chats**

- **Questions stay in the chat.** An approved orchestrator chat asks its own questions in the chat instead of on the board. The questions of the cards' agents still go on the board.
- **Tasks that could not be loaded.** A task folder that another program places in a project is loaded only when its `TASK.md` lists at least one valid acceptance condition. An orchestrator chat of the project is told which new tasks were left out and why.

**The screen**

- **Sending one Backlog card sends only that card.** A drag, a phone swipe, or Send to Todo in the details moves just that card, as `agboard mv <id> todo` does. A selection and an epic send still take the rest of the epic along.
- **Plan a version on the phone.** The version tag under a card's title in the phone's details opens a sheet with the project's versions.
- **Version names.** Typing `3.2.0` in the version menu lists it as `v3.2.0`.
- **Sleep times on the PC.** The daily sleep times are typed as `HH:mm`.
- **Only enlarged images zoom on the phone.** The page no longer zooms with a pinch, a double tap, or when a text field gets the focus.
- **The board language everywhere.** When the board language is Japanese, the reasons for a refused operation, the lines the board writes in the execution log, the history notes it writes, and the orchestrator approval question are in Japanese too.
- **Release-work cards are ready to send.** The card that `agboard version add` creates comes with acceptance conditions and a planned final result.

### Fixes

- Runs that wait for a slot start in the order of their cards on the board, also after you reorder the cards.
- A server restart while a run starts no longer leaves a second agent process working in the same folder.
- Changing a card's agent hands its waiting run to the new agent. Changing the agent of a running card, or deleting an agent whose card is running, is refused.
- A card in Backlog, in Done, or archived can no longer be started by an orchestrator chat.
- A waiting run whose folder was removed no longer keeps every other run from starting.
- The board stays readable while a long write holds the project, and a card that met its conditions during that time still moves to Done.
- `agboard message answer` goes through the board, so stopping a held final result and a notice's Redo and Stop work from the command line too.
- A person can edit the title and text of a Done card.
- Archiving several Done cards archives all of them or none.
- Only the card's agent can accept a note to the card.
- A failed stop and a Redo note that could not be sent are noted on the card.
- Opening a card's full-screen preview is fast on a large project.
- A card of an epic that runs alone shows its own execution log.
- Deleting a task, including one whose files are broken, never leaves half of it behind.
- On the phone, a card moved back from Doing no longer offers Backlog, and a card whose conditions cannot be read says so.
- Dropping a Backlog card twice no longer moves it back on the screen.

### Breaking changes

- **The run database of v3.0.0 is not opened.** v3.1.0 keeps `agboard.db` at a new schema version and does not convert the v3.0.0 database; the board refuses to start until it is moved aside. Your cards, epics, history, results, and agents are in files and are kept. The records of earlier runs, including their execution logs and the sessions a stopped card resumes, stay in the moved file and are not shown.
- **Files in old forms are invalid.** Fields and files that only earlier development builds wrote, such as `request.json`, are no longer read.
- **A planned epic's card needs `--force` to run alone.** `agboard orchestrate run <id>` for such a card is refused with `epic_run_required`.
- **Task folders placed by other programs need an acceptance condition.** Without one the task is listed as a problem instead of being loaded.

### Required update steps

Stop the board, upgrade, and move the run database aside before you start it again:

```sh
agboard stop
brew upgrade fooqoo/tap/agboard
mv ~/.agent-board/agboard.db ~/.agent-board/agboard.db.v3.0.0
mv ~/.agent-board/agboard.db.objects ~/.agent-board/agboard.db.objects.v3.0.0
agboard serve
```

A card you run again starts a new session and picks up its existing worktree and branch. The board no longer cleans up the worktrees that earlier runs left under `~/.agent-board/worktrees/`; remove the ones you no longer need with `git worktree remove`.

`agboard update` is not needed for this release. The plugin updates itself at the next agent session and brings the new `return` skill.

## v3.0.0

Agent Board v3.0.0 brings the name Agent Board and the `agboard` command back, and changes how you work with agents: the board starts every run, and you watch it and step in from one request screen.

### Changes

**The name**

- **Agent Project is Agent Board again.** The command is `agboard`, the data folder is `~/.agent-board`, and the repository is `FooQoo/agent-board`. The features you had are unchanged.

**Running work**

- **The board starts every run.** A run starts with **Run now** on a card, **Run epic** on an epic, the resume button of a card, or a request. Moving a card never starts a run, and there is nothing to connect or keep listening.
- **Stop and resume.** Stopping a run keeps its session, so a note or **Resume** continues the same conversation. You can also resume with another agent, which starts with the log of the earlier runs.
- **Automatic recovery.** A run that failed or stalled is resumed by itself within bounds, and one that hit a usage limit or needs a sign-in is handed to another agent. After a server restart the board resumes the saved sessions. When the bounds are used up, the board asks you what to do next.
- **An epic runs in one session.** One press of **Run epic** runs the whole epic with one agent, one worktree, and one branch.
- **A run sees only its own cards.** A session the board starts for a card or an epic gets a progress table with just those cards, so a change to another card no longer interrupts it.
- **Agents with roles and limits.** Register several agents, each with a tool (Claude Code, Codex, or a tool you register with `agboard provider`), roles (planning, execution), and its own limit of sessions at once. Each card gets its own git worktree, so cards run side by side. Claude Code and Codex need nothing else installed, and a card can be handed to another agent.

**Watching and stepping in**

- **One request screen.** From **Ask AI** you choose a target and send. A running session gets the request as a note, a stopped session is resumed with it, and a card that waits for an answer takes it as the answer. You can withdraw a question and stop the run from the same screen.
- **The execution log.** The **Execution log** button of a card shows what the agent says and which tools it calls. You can type a note to the live session, resume with another agent, or stop the run there. A finished card keeps its log.
- **Why a run stopped.** A card says the reason in words, such as awaiting your answer, stopped by you, retrying, or at the usage limit until a time. The card, `agboard ls`, and the progress table always agree.
- **Manage the board from a chat.** Run the `orchestrate` skill in a Claude Code or Codex chat you opened yourself and approve its request on the PC or the phone. The chat can then run, stop, move, and reassign cards as the screen does. It cannot change settings, remote access, or agents.

**Planning and finishing**

- **Planning from a request.** A request with no card starts a planning session with the agent you choose. The agent asks its questions on the board, and the plan lands in Backlog as an epic and cards.
- **Done means the planned results arrived.** An AI card needs an acceptance condition and a planned final result before it starts. It moves to Done by itself when the final result is registered and every planned result has arrived. A card can list several results, delivered with `agboard result add <id> --plan RP-<n>`.
- **Questions, notices, and sleep mode.** `agboard message ask` waits for your answer by default; with `--no-wait` the agent tells you what it decided and goes on. `agboard mode sleep` holds questions until sleep ends, and an urgent question still reaches you.

**The screen**

- **A tidier board.** Backlog cards swipe like the others, choices open in drawers, buttons that call the server show a spinner, and dialogs share one set of sizes on the PC, the tablet, and the phone. Text written by agents and by the board follows the language saved in the settings.

### Fixes

- A run whose session failed to start is retried.
- The provider session id is saved however short the run was.
- A denied operation no longer stops the run: the agent is told why and carries on.
- Codex usage limits are detected, and the run waits until the reset time.
- Choice buttons stay equal when a label is long.
- Editing the last acceptance checkbox directly in the file completes the card.
- Question images show in the task history.

### Breaking changes

- **New names.** The command, the plugin (`agboard@agboard`), and the Homebrew formula are `agboard`, the data folder is `~/.agent-board`, and environment variables start with `AGBOARD_`. Nothing named `agpj` is read or updated any more.
- **The storage formats changed.** `workspace.json` says `"format": "agboard-files"` and a `task.json` is format version 3. Older files are reported as invalid and left untouched; they are not converted.
- **Phone and ngrok sign-in start over.** Each phone signs in again with the passcode, and a saved ngrok token has to be saved again.
- **The resident session and external sessions are removed.** There is no `wait` command, no listening skill, and no connection code. A session you open yourself can manage the board only as an approved orchestrator.
- **Task work needs the assigned agent.** Only the session of the card's assigned agent can write a card in Doing or later.
- **Agent registers changed.** An agent has `roles` and `maxSessions` instead of a free-text role and a default flag.
- **AI cards need an acceptance condition and a planned final result to start.** A card in Backlog can be saved without them.

### Required update steps

Install the new command. The old `agpj` formula is not replaced, so remove it:

```sh
agpj stop
brew uninstall agpj
brew install fooqoo/tap/agboard
```

If you used the first Agent Board (v1.7.0 or earlier), run `brew upgrade fooqoo/tap/agboard` instead, and rename its old `~/.agent-board` folder first.

Move your data before you run `agboard` for the first time. Agent Board does not read `~/.agent-project` and does not convert stored files.

1. Move the data folder: `mv ~/.agent-project ~/.agent-board`.
2. In `~/.agent-board/shared/workspace.json`, change `"format": "agpj-files"` to `"format": "agboard-files"`.
3. Bring every task file to format version 3:

   ```sh
   node -e 'const fs=require("fs");for(const f of process.argv.slice(1)){const j=JSON.parse(fs.readFileSync(f));j.formatVersion=3;j.assignmentGeneration??=1;j.agentId??=null;j.runConnectionId??=null;fs.writeFileSync(f,JSON.stringify(j,null,2)+"\n")}' ~/.agent-board/shared/projects/*/tasks/*/task.json
   ```

4. Rename the `AGPJ_*` variables in your shell profile to `AGBOARD_*`, and the `<!-- agpj:generated:… -->` markers in release documents to `<!-- agboard:generated:… -->`.

Then replace the plugin:

1. Run `agboard setup` once. It installs the `agboard` plugin in Claude Code and Codex and asks to trust its Codex hooks.
2. Remove the old plugin, for example `claude plugin uninstall agent-project@agent-project`, delete `~/.codex/rules/agpj.rules`, and change the `Bash(agpj:*)` permission rule in your Claude Code settings to `Bash(agboard:*)`.
3. Sign in again on each phone, and save the ngrok token again if you use one (`agboard setup remote`).
4. Point each clone at the new repository: `git remote set-url origin https://github.com/FooQoo/agent-board.git`.

Start the board with `agboard serve`, then open **Settings** → **Agents** and add an agent with its **Tool** and roles: a v2.0.0 folder has no agents, and a card without one has no run button.

`agboard update` is not needed for this release. `agboard setup` installs the new plugin, and from then on the plugin updates itself at the next agent session.

## v2.0.0

Agent Board is now Agent Project, with the `agpj` command, and this release adds planning by version, release documents, Tailscale for phone access, and simpler run states.

### Changes

- **Agent Board is now Agent Project.** The command is `agpj`, installed with `brew install fooqoo/tap/agpj`. The data folder is `~/.agent-project`, the environment variables start with `AGPJ_`, and the agent plugin is `agent-project`. The board, the phone screens, the home screen app, and notifications say Agent Project. `brew install fooqoo/tap/agboard` still installs the last Agent Board, v1.7.0, which is kept as it was.
- **Plan work by version.** Create versions from the version menu in the PC header, from the version sheet on the phone, or with `agpj version add`. On the PC, the version button in the header opens the menu; on the phone, the version button beside the project switcher opens a sheet, and the top bar shows the logo alone. Choose a version to show only its cards, and the unplanned ones, in Todo, Doing, and Done; Backlog always shows every card, and **All** shows everything again. The button at the bottom of the menu makes the shown version the release version, and `agpj version release` sets or clears it. Each new version gets its own `docs/release/<version>.md`, copied from `docs/release/TEMPLATE.md`, and a Backlog card that asks for its release notes, planned for that version. In the Japanese screens, history, and pages, versions are written バージョン instead of 版.
- **Give tasks a planned version.** Set it in the task edit dialog, for all of an epic's tasks at once in the epic edit dialog, with `agpj add` or `agpj edit` (`--planned-version`, `--release-version`, `--unplanned`), or by hand in the `plannedVersion` field of `TASK.md`. Every change is recorded in the task's history. Cards show the version next to their date, and `agpj ls` and `agpj progress` can show only one version's tasks. The planned version is also the one field you and the AI can still change on Done and archived tasks.
- **Release documents and published records.** `agpj release doc --version <version>` (or `--release-version`) writes a section into `docs/release/<version>.md` listing the version's planned, verified, remaining, and moved tasks, and done tasks without acceptance conditions. Running it again replaces only that section and keeps your own text. Agents can also write version reports and retrospectives on a theme across versions. `agpj result add <id> --published <version> --link <url>` records that a task was published in a version, also on a Done task; release documents and reports count a task as published only with such a record.
- **Simpler run states.** A task is **Idle**, **Running**, or **Paused**, and only cards in Doing show it. A card that waits for your answer shows **Awaiting answer** in yellow instead, in any lane and for any assignee. When an agent asks you a question about a running task, the task is paused for it, and taking in your answer sets it running again. Agents cannot send a card from Doing back to Todo themselves; you can.
- **Reminders to review the board.** When no card has changed lane for 30 minutes and Doing holds a card that is not running, or Todo holds an AI card, agents are reminded to review those cards: resume what can continue, ask you before a waiting card goes back to Todo, and start ready Todo cards. A card whose decision was recorded in its history stays out of the reminder until the next lane move. When the reminder says a task has been running for a long time with no history entry, an agent that is not actually working on it pauses it with `agpj state <id> paused --actor ai --reason "<why>"`, and an agent that is working on it keeps going. Agents pause a task only on that reminder; you can pause one at any time.
- **Sending plans to Todo.** You send a Backlog plan from the board or with `agpj mv <id> todo --actor human`, with the same rules as before; `--force` confirms open questions. An agent can also send Backlog work (`agpj mv <id> todo --actor ai`, `agpj epic send <EPIC-ID> --actor ai`), but only when you tell it to, for example "start the plan" in the chat. It never sends on its own judgment and cannot use `--force`. The history records "An agent sent the task to Todo." with the reason.
- **Tailscale for phone access.** `agpj setup remote` and the PC connection settings let you choose Tailscale instead of ngrok. Tailscale needs no token or domain. Setup checks that Tailscale is installed, signed in, and has HTTPS certificates turned on, says what to do next, and shows the `ts.net` address when everything is ready. The passcode and device checks are the same as with ngrok.
- **Archive done cards by selection.** On the PC, the archive button in the Done header starts a selection with every done card picked; unpick the ones to keep and archive the rest. On the phone, use **Select and archive** at the foot of the Done lane, or swipe left past the end of the lane.
- **A tidier PC header.** Docs, Epics, Archive, and Settings are gathered in one menu at the right end of the header, so the project name and the version fit on a tablet in either orientation. The menu shows the same four items on every screen, with the open screen marked, and the Ask AI button is as tall as the menu button. The version button shows only a flag and the version.
- **Board and windows.** On touch screens such as an iPad in landscape, the board's lanes are at least 240px wide and scroll sideways when they do not fit; the layout with a mouse on a PC is unchanged. The messages window keeps the same size on every tab. The Backlog lane on the PC no longer has a dashed frame; its cards keep their dashed outline.
- **Smaller touches.** The notice after a move appears at the top right on the PC and below the header on the phone, with a close button, and goes away by itself. The Summary list keeps the newest ten; older summaries are hidden but kept in the files. In the first-run guide's Ask AI step you can attach the sample cards to the request with Attach task.

### Fixes

- **The memo field stays visible on the phone.** Typing a memo on the phone answer sheet no longer leaves the field behind the footer and the keyboard.
- **Phone cards match the PC.** A phone card shows the owner icon, and labels its run state only in Doing, the same way as a PC card.
- **A moved card stays put on the phone.** After you move a card between lanes on the phone, it no longer jumps back to its old lane for a moment while the board refreshes.
- **The phone selection buttons are the same size.** The send and cancel buttons of the phone selection drawer now have the same width and height.

### Breaking changes

- **New command, data folder, and variables.** `agboard` is now `agpj`, `~/.agent-board` is now `~/.agent-project`, and `AGBOARD_*` environment variables are now `AGPJ_*`. Agent Project does not read the old folder or variables, so move them yourself (see below).
- **New agent plugin.** The plugin is `agent-project@agent-project`, its hook runs `agpj hook`, and agents receive `AGPJ_PROGRESS`, `AGPJ_ERROR`, and `AGPJ_NOTICE`. Codex uses `~/.codex/rules/agpj.rules`. The old `agent-board` plugin does not work with `agpj`.
- **Phone and ngrok sign-in start over.** The remote access cookies and the keychain entry have new names, so each phone signs in again with the passcode, and a saved ngrok token has to be saved again.
- **Other renamed names.** HTTP headers start with `X-Agpj-`, the release document markers are `<!-- agpj:generated:start -->` and `<!-- agpj:generated:end -->`, and the code signing identifier is `io.github.FooQoo.agent-project.agpj`.
- **`agboard send` is removed.** Use `agpj mv <id> todo --actor human`, with `--force` to confirm open questions.
- **Run states are `idle`, `running`, and `paused`.** `pending` is no longer a run state, and a file that stores it is reported as invalid. Waiting for an answer is now the `awaitingAnswer` flag in the task JSON, set while the task refers to an open question; list such tasks with `agpj ls --awaiting-answer`. Only AI tasks in Doing can be `running` or `paused`, a task that enters or leaves Doing becomes `idle`, and in Doing only idle to running, running to paused, and paused to running are allowed; other changes are refused with `invalid_state_change`.
- **New storage format name.** The shared folder's `workspace.json` now says `"format": "agpj-files"`. A folder that still says `agboard-files` is reported as invalid and left untouched.

### Required update steps

Install the new command. The old `agboard` formula stays and is not replaced:

```sh
brew install fooqoo/tap/agpj
```

Move the data folder before you run `agpj` for the first time. If `~/.agent-project` already exists, `mv` puts the old folder inside it as `~/.agent-project/.agent-board`. In that case, first stop `agpj` with `agpj stop` and rename the existing folder out of the way, for example to `~/.agent-project.new`. If the move already happened, move the folder back with `mv ~/.agent-project/.agent-board ~/.agent-board` and start again.

To keep your boards, stop the old server, move the data folder, and rename any `AGBOARD_*` variables in your shell profile to `AGPJ_*`:

```sh
agboard stop
mv ~/.agent-board ~/.agent-project
```

Agent Project does not convert stored files. Before you start it, edit the moved folder by hand:

- In `~/.agent-project/shared/workspace.json`, change `"format": "agboard-files"` to `"format": "agpj-files"`.
- In each `task.json` under `~/.agent-project/shared/projects/*/tasks/`, change `"agentStatus": "pending"` to `"agentStatus": "idle"`. Open questions still mark the task as awaiting an answer.

Then run `agpj setup` to install the new plugin for Codex and Claude Code and to trust its Codex hooks. `agpj update` does not do this, because the plugin is new. Afterwards remove the old plugin from each agent (for example `claude plugin uninstall agent-board@agent-board`, and disable `agent-board@agent-board` in Codex), delete `~/.codex/rules/agboard.rules`, and start a new agent session.

Start the board with `agpj serve`. If you use phone access, save the ngrok token again with `agpj setup remote`, or choose Tailscale, and sign in on each phone with the passcode.

## v1.7.0

A release that adds the Backlog lane for plans only a person can start, pages the archive, lets you attach tasks to a request, and polishes the phone board.

### Changes

- **A Backlog lane holds the AI's plans.** When you ask the AI only to plan, it puts the plan in the new Backlog lane, the first lane of the board on the PC and the phone, and never starts it. The lane shows its own count and marks cards that still have an open question. If the AI cannot tell whether you want a plan or the work done, it asks you first. A request to do the work still creates ordinary Todo tasks.
- **Only a person sends a plan to Todo.** Select cards in the Backlog and send them together, drag them onto a lane, send one card or a whole epic from its details, or use the commands below. A card with an open question is named in a confirmation before it moves, and a notice appears only when a send fails. A person can also drop Backlog cards on Doing or Done, which follows the same rules. The AI cannot move, start, or send a Backlog card.
- **Moves show at once.** Moving one card between lanes, by a drag on the PC, a swipe tile on the phone, or the details, shows it in its new lane right away. If the board refuses the move, the card goes back and a notice says why.
- **Phone Backlog selection drawer.** On the phone, selecting Backlog cards opens a small drawer that leaves the board usable behind it. Pull it down or close it to end the selection. Swipe the Backlog lane to the right past its start, like the Done lane's swipe for archiving, to start selecting without scrolling to the bottom.
- **Send a card back to the Backlog.** A person can move a Todo card the AI has not started back to the Backlog, by dragging it on the PC or holding it and swiping right on the phone.
- **New commands for the Backlog.** `agboard send <id>` sends a card to Todo, `agboard epic send <EPIC-ID> [--tasks 1,2]` sends an epic's cards in one all-or-nothing step, and `agboard add --backlog` creates a card in the Backlog. `--force` on the send commands confirms open questions. `agboard mv <id> backlog --actor human` takes an unstarted Todo card back.
- **The Japanese UI says バックログ and 未着手.** The Backlog lane is バックログ, and Todo is written 未着手 in the Japanese screens and pages.
- **The archive loads as you scroll.** The archive list on the PC and in the phone Archive drawer is shown newest first by the time of archiving and loads more cards as you scroll, so a long archive opens quickly.
- **Attach tasks to a request.** The Ask AI dialog and sheet have an **Attach task** button. Search tasks by number or title, check the ones you mean, and their numbers are added to the end of the request.
- **Ask AI opens your requests.** After you send a request, the Messages list opens on the Your requests tab.
- **Summary results link to the task's result.** Each result in a Summary is a link that opens the task's Results tab at that version, in the same page, on the PC and the phone. Closing the task returns to the Summary where you left it. Ctrl or Command click still opens a new tab. Summary windows now end on clean clock times, such as every hour on the hour, instead of depending on when the server started.
- **Phone board refinements.** The phone board opens on the Doing lane, and its cards no longer repeat the project name. Pull down to refresh the Messages list. A Summary card only swipes to the left, so a swipe to the right changes tabs. In the enlarged image view you can pinch, pan, and double-tap to zoom.
- **Agents record less history.** The skill and the reminder now ask agents to record only the decisions and grounds a reader needs later, instead of every step.

### Fixes

- **The phone bottom bar hides with the keyboard.** The navigation bar no longer stays above the keyboard when you type in a question's answer note.
- **Message tabs fit their content.** Each message tab is as tall as its own content rather than as tall as the long Summary tab, and an opened message starts at the top after you answer or go back.
- **The message loading spinner is centered** on the PC and the phone.

### Breaking changes

- **AI drafts no longer exist; plans go to the Backlog.** The product does not convert old AI drafts. A task or epic file that still holds `"draft": "ai"` is reported as a problem, left off the board, and never rewritten. To keep such a plan, recreate it as a Backlog card with `agboard add --backlog`. The API accepts only `"human"` or `null` for `draft`.
- **`agboard start` and `agboard epic start` are removed.** Use `agboard send` and `agboard epic send`. The errors `ai_draft_needs_start` and `task_is_ai_draft` are gone.
- **The AI cannot move Backlog cards.** An agent's `mv`, `state`, or `send` on a Backlog card is refused with `task_in_backlog` or `human_only`. A Backlog card is also left out of the next-task list, reminders, `wait`, and the resident push.
- **The archive API is paged.** `GET /api/projects/{id}/archive` now takes `limit` and `cursor` and returns one page with `nextCursor`. The old full-list response is removed.

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

Restart `agboard serve` after the upgrade. `agboard update` is not needed: this release changes no hook command, so the plugin updates itself at the first agent session after the upgrade.

## v1.6.1

A release that fixes three command-line and phone board problems, and makes a missing option value an error instead of a wrong record.

### Changes

None.

### Fixes

- **`agboard epic edit --waves` accepts options after the waves.** A command such as `agboard epic edit <EPIC-ID> --waves 24 25,26 --json` failed with "waves is invalid", even for a single wave, because the option after the waves was read as another wave. Agents following the skill's examples could not set an epic's order. Options can now follow `--waves` in any order, and `--waves ""` still clears the order.
- **A forgotten value no longer records the next option as text.** In a command such as `agboard history add <id> --reason --json`, the missing reason took `--json` as its text and saved it to the task. Text options such as `--reason`, `--summary`, `--message`, and `--desc` now stop with an `invalid_argument` error when their value is missing, and nothing is recorded.
- **Archive all works on the phone after a swipe.** On the phone board, after you swiped a card in the Done lane, the Archive all button and other controls in the lane did not respond to a tap. They now respond whatever you did before.

### Breaking changes

- **Text that starts with `-` must be attached with `=`, given in a file, or read from standard input.** Text options no longer take a following word that starts with `-` as their value. `agboard history add <id> --reason "- item"` now fails, with a hint to write `--reason="- item"` instead. The same applies to a whole `TASK.md` or `EPIC.md` passed on the command line, because it starts with `---`: use `--desc="$(cat TASK.md)"`, `--desc-file TASK.md`, or `--desc-file -` with the text on standard input. Scripts and agent instructions that pass such text as a separate word need this change. The bundled skill already uses these forms.

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

Restart `agboard serve` after the upgrade. `agboard update` is not needed: this release changes no hook command, so the plugin updates itself at the first agent session after the upgrade.

## v1.6.0

A release that brings the results of the work to your phone: agents deliver results you can look at while they keep working, the board notifies an iPhone, and the phone board gets a bottom bar, an archive list, and a redesigned layout.

### Changes

- **Agents deliver results.** An agent records the first thing you can look at, such as a draft video or UI captures, with `agboard result add` and keeps working without waiting for a reply. A result has a title, a short summary, up to 20 images, and a link or storage location of the main artifact, and it is marked in progress or final. A result needs no reply; a choice you must make is still asked as a question. `agboard result ls` lists a task's results. An agent that finishes a task without a final result is reminded to record one.
- **Read results on the board.** Task details have a new **Results** tab on the PC and the phone. It lists results newest first with a badge, version, time, title, summary, and images you can enlarge and swipe through. A web link opens in a new tab; any other value is shown as text. A result can also be opened from an address that names the project, the task, and the version.
- **Notifications on an iPhone.** Add the board to the Home Screen, open it from the icon, and choose **Enable notifications**. No other app or account is needed, and notifications are encrypted from your PC to the phone. **Notification settings** in **Settings** switches results, questions that need your decision, and history additions one by one. Each notification shows the card's title with one short line, and tapping it opens the result, the question, or the card.
- **Summaries of results.** The board records a summary of the results of each period (every 30 minutes, 1, 2, or 4 hours, or off; every hour at first). A new **Summary** tab in **Questions & requests** lists them; delete one with the trash button or a swipe. The summary notification opens that tab.
- **Your phone is remembered.** Entering the passcode registers the phone, so it opens the board again without the passcode after the 12-hour session ends, after a pause and resume, or after the PC restarts. The connection dialog lists **Registered phones**, and **Remove** signs a phone out at once. **Stop connection** is now **Pause connection**, which keeps the token and the registered phones.
- **Keep the same address.** Enter a domain your ngrok account owns (the **ngrok domain** field or `AGPJ_NGROK_DOMAIN`), and the address stays the same after every start, so bookmarks and Home Screen icons keep working.
- **Set up remote access from the command line.** `agboard setup remote` saves the domain, the token, and whether the connection is on; plain `agboard setup` offers it on a terminal. `agboard show remote` shows the saved settings and the connection state, and with `--project` prints the phone address and passcode.
- **A new phone layout.** A bottom bar with **Board**, **Messages**, **Ask**, **Archive**, and **Settings** replaces the messages band. Messages shows the number of open questions. Drawers slide up over the board, and the bar stays in front of them. Pull a lane down to refresh it. The Home Screen app and the header keep clear of the status bar, the Dynamic Island, and the home indicator, and a tablet keyboard no longer hides the field you type in.
- **Review and restore archived tasks on the phone.** **Archive** in the bottom bar opens the archived tasks, newest first, as the same cards as the lanes, each with the lane it returns to and the day it was archived. Swipe a card to the left to restore it to the lane it came from, and it leaves the list at once. A long archive scrolls smoothly. To archive every Done card, swipe past the Done lane to the left (an Archive all icon appears as you swipe), or use **Archive all** below its cards.
- **Faster moves.** Dragging a card to another lane, or moving it with a lane button on the phone, now moves it at once with no confirmation. If the card was moved meanwhile, nothing changes and a notice names its lane.
- **Answer with pictures.** Add images to an answer (picked or pasted, up to 20 images and 50 MiB) and they are handed to the agent with the answer. Agents can also attach images to a question with `message ask`. On the phone the picked images are large enough to tap, and a tap enlarges them. Enlarged images can be swiped through, and a single tap on **Send request** or **Send answer** sends while the keyboard is open.
- **Order epics in waves.** An epic's tasks now run in waves: tasks of one wave can run in parallel, and a wave starts when every task of the earlier waves is Done. Edit the waves by dragging in the epic's progress panel or with `agboard epic edit --waves`. The next-task list, `agboard wait`, and the resident agent hold back tasks of later waves.
- **A turn-end checklist for agents.** When a Claude Code or Codex agent ends a turn, the hook reminds it once about a question it asked only in the chat, or a result it did not record. The agent instructions are also split into short topics, and agents keep replying in the language you chose in the settings.
- **A clearer resident agent.** The **Resident session** is now the **Resident agent**, with a log pane in its dialog, history of the last five launches, and a confirmation before you stop an agent that is working. It shows when an agent is waiting for its subagents, lists sessions you started yourself while they are in use, and shows work that waits for a person as **On hold** rather than as an error. If the agent stops on an error, its tasks get a history entry and return to Idle so another agent can take them over.
- **Smaller improvements.** Loading and updating show the same turning mark as a working task instead of text, the settings buttons are centered, Docs gets a comparison with AI-DLC and spec-driven development, and the home icon is white.

### Fixes

- **A wait is no longer woken by a save that changes nothing.** An agent waiting with `agboard wait` could be woken when another tool saved a task file without changing it. The wait now confirms the change first; a real change is still reported about a quarter of a second later.
- **Restarting ngrok no longer hangs.** Starting the remote connection again after a stop completes instead of waiting forever.
- **Fewer layout glitches on the phone.** The scrollbar no longer covers cards, and the header, bottom bar, and drawers keep clear of the screen edges.

### Breaking changes

- Two files saved by this version are refused by earlier versions of `agboard`: a task with a result records it in its `task.json`, and a saved ngrok domain is written to `monitor-connection.json`. After you use v1.6.0 on a data area, do not go back to an older `agboard` on the same data.
- An epic's task order is now `waves`. `agboard epic edit --priority` and the `priority` list in `EPIC.md` are replaced by `--waves` and `waves`; an existing `priority` list is no longer applied, so set the waves again.
- `agboard remote` is now `agboard show remote` (with `--project` to print the address and passcode).

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

Restart `agboard serve` after the upgrade, then run `agboard update` once. It is needed for this release: the Agent Board hook for Claude Code and Codex now also runs when an agent ends a turn (`Stop`), and Codex runs a plugin's hooks only after you trust the changed hook definition. To get notifications on an iPhone, add the board to its Home Screen and enable them in the settings.

## v1.5.2

A release that retells the first steps around Ask AI: you send a request, the agent plans it as tasks, you answer its questions, and the tasks reach Done on their own.

### Changes

- **A new first-run guide.** The guide now walks through the way you work with Agent Board: send a sample request with **Ask AI**, see the agent turn it into an epic and draft tasks with acceptance conditions, answer the agent's question, then watch it start the plan and move the cards to Done. It is still simulated in your browser and changes nothing on your board. Open it again any time from **Settings**, **Tutorial**, **Try it**.
- **A new demo video and guide pages.** The video on the documentation site and the introduction follow the same story, from a request with **Ask AI** to automatic Done. The Quickstart starts with **Ask AI**, and its hands-on practice sends a request and plays the agent that takes it. The guide's screenshots show the current board.

### Fixes

None.

### Breaking changes

None.

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

Restart `agboard serve` after the upgrade. `agboard update` is not needed: this release changes no hook command, so the plugin updates itself at the first agent session after the upgrade.

## v1.5.1

A release that makes the PC board work better on a tablet, stops a stopped server from hanging, and leaves adding tasks to agents and the CLI.

### Changes

- **Swipe between tabs on a tablet.** On the PC board with a touch screen, swipe the task details panel sideways to move to the next or previous tab; the next tab follows your finger, as the tabs of a task do on a phone. A swipe anywhere in the body of the **Messages** modal switches between its tabs too. A mouse does not drag the panel, so you can still select text with it, and a swipe that starts on a button, a link, code, an image, or a table that scrolls sideways is left to that element.
- **Typing above a tablet keyboard.** When the software keyboard opens in a dialog, such as **Ask AI**, an answer, or the task editor, the dialog shrinks its header and footer and hides the fields you are not typing in, so the field you are typing in stays visible above the keyboard.
- **Remote connection settings stay on the computer.** A page opened through remote access no longer shows the **Remote connection** row in **Settings**, even on a tablet wide enough for the PC layout. Start and stop the connection on the computer that runs `agboard serve`.

### Fixes

- `agboard stop` and stopping the server from the board now end the server even when a Keychain request is still waiting for an answer, such as a macOS permission prompt nobody answered. Before, the server could keep running after it said it had stopped.
- Centered dialogs on an iPad no longer jump to the top of the screen when no text field has the focus, for example after a pinch zoom.
- The **Docs**, **Epics**, and **Archive** buttons in the header have the same width, and show only their icons on a narrower window.

### Breaking changes

The board no longer has a form for adding a task by hand: the menu beside **Ask AI** and its **Add a task manually** item are gone. Ask the agents with **Ask AI**, or add a task with `agboard add` (see [CLI](https://fooqoo.github.io/agent-board/guide/reference/cli)). Agents and the CLI create tasks as before, and editing an existing task in the full editor is unchanged.

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

Restart `agboard serve` after the upgrade. `agboard update` is not needed: this release changes no hook command, so the plugin updates itself at the first agent session after the upgrade.

## v1.5.0

A release that lets the board keep an agent on the job: start a Claude Code or Codex session from the board's Settings, and it stays attached, and the board hands it your requests, answers, and tasks while it is idle.

### Changes

- **Start an agent session from the board.** Open **Settings**, choose **Resident session settings** on the **Resident session** row, and start one headless Claude Code or Codex session in the project's folder from the dialog that opens. There is one such session in total, whichever tool or project. The board sends it your requests, the answers to its own questions, and tasks that are ready, only while it is idle: the open requests together in one message, the answers together in one message, and tasks one at a time. The session does not run `agboard wait` itself. Choose its model first: for Claude Code, the default or `opus`, `sonnet`, `haiku`, or `fable`; for Codex, one from its own model list. The `claude` or `codex` command must be on the `PATH` of `agboard serve` and signed in.
- **It runs unattended, with automatic approval.** Nobody watches a session the board starts, and it never stops to ask you: Claude Code runs in auto mode and Codex in its workspace-write sandbox with automatic review. Automatic review can approve actions you would not. Start these sessions only in projects you trust, and stop the session from the board when you are done. The dialog warns about this each time. Only the board on your own computer can start or stop one; the phone connection cannot, and **Settings** hides the **Resident session** row on a page opened through remote access.
- **The board sends it work, in order.** When the session is idle, the board sends it the answers to questions that session asked, then your open requests, then the first task that is ready. Requests you already accepted and tasks already running are not sent again. Claude Code is driven over its two-way stream-json mode and Codex over `codex app-server`, so the board knows when a session is attached, working, or waiting without a wait command. Permissions behave as before.
- **It keeps itself running.** If the session stops by itself, the board starts it again with a growing delay, and marks it failed after repeated crashes until you start it again. A session that never attaches is replaced. The session asks you questions only on the board, and keeps working on other tasks while it waits for the answer.
- **Items it cannot handle are shown, not retried forever.** If an item is not handled, the board sends it again after 30 seconds, then 5 minutes, and after the third failure stops sending it. The dialog and the PC footer then show **Some items could not be handled** with each item's name and the reason. Handle the item on the board, or restart the session.
- **Start it with Agent Board.** Turn on **Start automatically when Agent Board starts** in the dialog, and the board starts the session with the tool, model, and project you had open each time Agent Board starts. Turning this off does not stop a running session.
- **See what is attached.** The dialog shows the session's state, which stays on **Working on a task** while it works, and how many agent sessions are attached to the board, counted as sessions the board started and sessions you started yourself. On the PC, the footer shows the tool with a dot while a session is started or auto-start is on, and clicking it opens the dialog. On the phone board, the same indicator is display-only in the status line at the bottom, after the connection state. A session you started yourself and left on `agboard wait --until task` is not affected: it keeps waiting on the board, counts beside the board's session as an external session, and is never limited.
- **Keep any session on the board.** The new `wait` skill (`/agent-board:wait` in Claude Code) keeps the session you are talking to on the board: it listens with a 3600-second idle timeout when you give none, waits again after every `idle_timeout`, and stops only when you interrupt it or an error stops it. `agboard skills resident` prints the procedure a resident session follows.
- **Answer with only a note.** A question with choices can also be answered with a note alone, when none of the options fits. **Send answer** is enabled once you choose an option or write a note; a note-only answer has no choice in the history and in what agents receive.
- **A recommended task body.** The template from `agboard skills task-template` suggests the headings Background, What to do, Approach, and Verification results, written in the board's language. They are recommended, not required, and existing tasks stay valid.
- **Agents work in parallel worktrees.** The Skill tells an agent to start every task whose dependencies allow it without waiting to be told, and to give each task that changes a Git repository its own branch in its own worktree.
- **Remote access is generally available.** The **Public preview** badge and notice are gone from the **Remote connection** dialog and from the Remote access guide. [Feature stages](https://fooqoo.github.io/agent-board/guide/feature-stages) lists its supported range and limits among the generally available features.
- **Resident sessions are a public preview feature.** The **Resident session** dialog shows a **Public preview** badge and notice with a link to Feature stages. The session runs unattended with automatic approval and depends on the `claude` stream-json interface and on `codex app-server`, which Codex marks as experimental, so it may change when those CLIs update.
- **"Task listening" is now "Questions and requests".** It stays in public preview. A session you open yourself keeps itself on the board with `agboard wait --until task` or `/agent-board:wait`, and receives your requests, the answers to its questions, and tasks. Two sessions can still pick the same task; only requests and answers are protected, because the first `message accept` wins.

### Fixes

- Diagrams in documents and in the editor preview use the page's font and no longer clip the bottom of their labels, which was reported on a phone through remote access.
- Mermaid diagrams on the documentation site no longer cut off the bottom of their labels, most visibly on phones and in Japanese.

### Breaking changes

Questions saved by this version record which session asked them (`askedBy`), and earlier versions of `agboard` refuse to read such a file. After you use v1.5.0 on a data area, do not go back to an older `agboard` on the same data.

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

Restart `agboard serve` after the upgrade, and start new agent sessions. `agboard update` is not needed: this release adds the `wait` skill to the plugin and changes no hook command, so the plugin updates itself at the first agent session after the upgrade and applies from the session after that, and Codex trusts the unchanged hooks by itself. To start a session from the board, `claude` or `codex` must be installed and signed in on the computer that runs `agboard serve`.

`agboard update` is still useful when you turned the automatic update off, when there was no network or no `git` for it, when the agent told you the update did not complete, or to repair the plugin.

## v1.4.1

A release that removes approval requests: the agent starts its own AI drafts once its questions are answered, works on several tasks in parallel, and now gets its Agent Board instructions from the command itself, so a plugin update no longer needs a manual step.

### Changes

- **Approval requests are gone; the agent starts its own drafts.** The agent turns a request into AI drafts, asks its questions, and starts the drafts itself once they are answered, with `agboard start <ID> --actor ai` or `agboard epic start <EPIC-ID> --actor ai`. The board no longer shows an approval request or a start-approval screen.
- **The Skill works in parallel.** The main agent orchestrates and hands tasks to subagents, and it checks `nextTasks` to see what to run next.
- **The progress table lists the next tasks.** `agboard progress --json` and the hook output carry `nextTasks`: up to three recommended AI tasks, each with a `why`. The text `agboard progress` shows them under "Next tasks".
- **A `remote` skill gives you the phone URL.** `/agent-board:remote` hands out the phone URL and passcode for remote access.
- **Ask AI is a chat-style input.** The request is plain text with an image button and a send button in a bottom toolbar, images show as thumbnails you can remove, and closing the input asks before it discards what you typed. On a phone the sheet stays above the keyboard with its toolbar visible and only the field shrinks; on iOS the field no longer zooms the page.
- **Phone: Archive all on the Done tab.** **Archive all** sits below the cards on the Done tab.
- **The message band is simpler.** Its button is now **Questions & requests**, and each entry shows only its name and count; the "waiting to be picked up" note is gone from the band. On a phone, pressing a count opens the list on that tab.
- **Phone: swipe between message tabs.** Swipe sideways anywhere in the message list, even when a tab is empty, to switch its tabs.
- **Phone: the running icon spins.** The Running icon on cards in the phone lanes rotates, as on the desktop board; it stays still when the system asks for reduced motion.
- **Phone: answering a question works like Ask AI.** The answer opens in a sheet that fills the screen above the keyboard, with the buttons in a footer. Opened from the message list, its secondary button is **Back to list**; opened from a card, it is **Later**. Markdown in the question, including tables and code blocks, fits the sheet and scrolls inside it.
- **Tablets: dialogs stay above the keyboard.** When the on-screen keyboard opens, a centered dialog moves into the visible area and shrinks to fit, so its buttons stay reachable.
- **Every Markdown editor looks the same.** Markdown editors share the Ask AI frame and padding.
- **The Skill text now comes from `agboard`.** `agboard skills` prints the instructions of the `agent-board` skill, and the plugin's skill only runs it. After you upgrade `agboard`, even a session that is already open gets the new instructions the next time it uses the skill.
- **The plugin updates itself.** When an agent session starts and its Agent Board plugin differs from the one your `agboard` ships, `agboard` reinstalls the plugin in the background; it applies from the following session. Set `AGPJ_NO_PLUGIN_AUTO_UPDATE=1` to turn this off.
- **The documentation calls Agent Board a shared workspace** instead of a work harness.

### Fixes

- **The board no longer gets stuck showing an empty project.** When a project's files were deleted and written back while `agboard serve` was reading them, the board could keep showing no tasks until the next change. It now reads the files again on every reload.

### Breaking changes

- **`start_approval` is removed.** The `start_approval` question kind and the approval UI are gone. An agent or script that asks a `start_approval` question must place the plan as AI drafts, ask its questions, and start the drafts with `--actor ai` once they are answered.

### Required update steps

Update the command and start new agent sessions:

```sh
brew upgrade fooqoo/tap/agboard
```

Restart `agboard serve` after the upgrade, and start new agent sessions. `agboard update` is not needed. The first agent session after the upgrade starts the plugin update in the background, and the new plugin applies from the session after that; the Skill text is already the new one, because it comes from `agboard`. Codex trusts the new hooks by itself when the hook definition is the one your `agboard` ships.

`agboard update` is still useful when you turned the automatic update off, when there was no network or no `git` for it, when the agent told you the update did not complete, or to repair the plugin.

## v1.4.0

A release that turns questions into messages: the AI's questions and your requests to the AI share one band, and a plan the AI proposes is reviewed and started as one card.

### Changes

- **Messages on the board.** A **Messages** band above the lanes shows **AI's questions** (questions and plans to approve) and **Your requests** (waiting to be picked up). **Open the list** to answer a question, review a plan, or withdraw a request. On a phone the list opens as a bottom sheet.
- **Ask AI.** **Ask AI** in the header, and on the phone's band, sends the agents a request written in the same rich editor as a task, with pasted or attached images. A request is not tied to a task or an epic; it shows as **Waiting to be picked up** until an agent accepts it. Adding a task yourself stays in the menu next to it, as **Add a task manually**.
- **Plans start when you say so.** Tasks and epics an agent creates are AI drafts. They are not shown as lane cards: one dashed **Proposed plan** card at the top of Todo, or its row in the list, opens a review with the goal, the tasks that will start, and the open questions. **Start with this plan** starts them, and **Later** leaves them as they are. A plan cannot start while a question about it is unanswered. Only a person can start a plan, also from the command line with `agboard epic start <EPIC-ID>` or `agboard start <id>`.
- **One file per question or request.** Each question and request is one Markdown file, and its answer or acceptance is written into the same file. A question has choices or none; without choices it is answered in words. The commands are `agboard message ask`, `answer`, `send`, `accept`, `ls`, `show`, `withdraw`, `wait`, `link`, and `unlink`.
- **Agents pick up requests.** Open requests appear in the progress table and the hook output, `agboard wait --until task` returns them before any task, and an agent takes one with `agboard message accept`, so two agents do not take the same request.
- **Agents receive your answers.** An answer an agent has not taken in yet appears in the progress table and the hook output, and `agboard wait --until task` returns it first. The agent records that it took the answer in with `agboard message accept`; `agboard message ask` and `agboard message wait` do this for the answers they return. Until then the question stays in **AI's questions** as **Answered, waiting for an AI**, where you can read your answer, and it is not counted as waiting for you.
- **Simpler waiting.** A task waits (Pending) only while a question it refers to has no answer, or a file it refers to cannot be read.
- **完了条件 in Japanese.** The Japanese screens and documentation call acceptance conditions 完了条件.
- **The guide follows the new work model.** The user guide explains the Messages band, Ask AI, and the plan review, and the guide's pages are arranged around how you hand work to agents.

### Fixes

- Replacing a task's body with `agboard edit --desc-file` no longer drops the task's references to its questions.
- iOS Safari no longer enlarges the text in a wide table column.
- On a phone or tablet, typing in the rich editor (Ask AI, adding or editing a task) no longer makes iOS zoom the page in.
- The Messages band keeps its margin above the lanes, and the project switcher keeps a finger-sized button in a crowded header on a touch screen.
- The first-run guide no longer loses its highlight when the board appears after the guide opens.

### Breaking changes

- **`agboard qa` is replaced by `agboard message`.** The API moves from `/api/projects/{id}/qa…` to `/api/projects/{id}/messages…`, and the board summary returns `messages`.
- **Start approvals are gone.** An agent no longer asks a "start this plan?" question. It places the plan as AI drafts, and a person starts it from the board or the command line. Questions no longer have a `kind`.
- **`isDraft` is replaced by `draft`.** Task and epic files and the API use `draft` with `null`, `human` (a person's unsaved draft), or `ai` (an agent's proposal).
- **Earlier questions are converted once.** On first read, unanswered questions move to the new files and answered ones are dropped. An unanswered start approval becomes AI drafts of the tasks it covered, which you start from the board.

### Required update steps

Update the command, then move the plugin to the same version:

```sh
brew upgrade fooqoo/tap/agboard
agboard update
```

`agboard update` is needed: the Skill now tells agents to accept requests and answers and place plans as AI drafts with `agboard message`, and the plugin's version must match the command; otherwise a new agent session asks you to run it. Restart `agboard serve` after the upgrade, and start new agent sessions so they load the new Skill.

## v1.3.0

A release that brings the whole board to your phone: below 768px the board shows one lane at a time, and the ngrok address opens the same board behind its passcode.

### Changes

- **One board for every screen.** Below 768px wide, the board shows its phone screen; at 768px and wider, the lanes. The mobile monitor is no longer a separate page: the ngrok address opens this same board, and the project switcher in the header lists every project, as on the PC.
- **One lane at a time on the phone.** Tabs at the top show each lane with its number of cards. Tap a tab, or swipe sideways, to change lanes.
- **Move and archive cards from the phone.** Hold a card to choose it, then swipe it to show its buttons: move it to the next or the previous lane, or archive it after a confirmation. The Done lane has **Archive all**, which is unavailable while the lane is empty. Deleting for good is still done from the archive.
- **The Unanswered questions band starts closed.** Its header shows how many questions are open. Open it to list them, pick one to answer it alone, or answer them all with **Answer them**. This is the same on the PC and the phone.
- **`agboard remote` hands you the phone link.** While the ngrok connection is up, `agboard --project "<name>" remote` prints the connection state, the address of that project, and the passcode, and `--json` prints them as JSON, so an agent can give you a link without you opening the connection dialog. It runs on the PC only and starts nothing.
- **The first-run guide works on the phone and through ngrok.** The guide now runs in the browser only: its sample cards and the agent's moves are drawn on the screen, and the board keeps only whether you have seen it. **Try it** under **Tutorial** in the settings shows it again, on the PC or the phone.
- **Easier to use with a finger.** Touch screens get larger buttons, a card can be dragged at once from its grip, and the board and its dialogs keep their size while a tablet's or phone's keyboard is open. The field you type in stays above the keyboard.

### Fixes

- Opening a dialog or an answer sheet on a touch screen no longer brings up the keyboard before you choose a field.
- On a tablet, the keyboard no longer squashes the board and an open dialog into the strip above it.
- The **Docs** label stays visible on a tablet held sideways.

### Breaking changes

- **The ngrok address opens the whole board.** Whoever enters the 4-digit passcode can use the board for up to 12 hours, as on the PC: read every project, and add, edit, move, archive, and delete tasks and epics. Earlier versions only let the phone answer questions and check conditions. Only the connection settings stay on the PC. Give the passcode only to people you would let use your board.
- **Addresses ending in `/monitor/` are no longer served.** The separate monitor page and its API are removed, and old links show a not-found answer; there is no redirect. On the PC, open the mobile connection settings, scan the current QR code again, and replace saved bookmarks with the new address.

### Required update steps

Update the command, then move the plugin to the same version:

```sh
brew upgrade fooqoo/tap/agboard
agboard update
```

`agboard update` is needed: the Skill now tells agents how to open the board on your phone with `agboard remote`, and the plugin's version must match the command; otherwise a new agent session asks you to run it. Restart `agboard serve` after the upgrade so the phone loads the new board.

## v1.2.1

A release that lets you answer a task's questions from its card and send them at once, and that makes the board's buttons safe to press twice.

### Changes

- **Answer a task from its card.** **Answer the question** on a card now opens only the questions that task waits on, and **Send** on the last of them sends the answers at once, with no review step. Answers you hold for other tasks are not sent. The **Unanswered questions** band still lets you answer every question and send them together with **Send all**. The mobile monitor works the same way.
- **The browser demo is simpler.** It starts with a single project named `demo` and one unanswered question.

### Fixes

- Pressing a button of the first-run guide twice, such as **Finish and get started**, no longer shows an error. The guide's buttons and an epic's delete and finalize now wait for the first press to finish.
- The guide's spotlight now covers its sample cards, instead of other cards at the top of the lane.

### Breaking changes

None.

### Required update steps

Update the command, then move the plugin to the same version:

```sh
brew upgrade fooqoo/tap/agboard
agboard update
```

The Skill and the Hook do not change, but `agboard update` is needed so that the plugin's version matches the command; otherwise a new agent session asks you to run it.

## v1.2.0

A release that lets you hand a request to an agent and answer its questions in one place, with a plugin that sets up your agents in one step.

### Changes

- **Set up your agents with one command.** `agboard setup` installs the Agent Board plugin, which holds the Skill and the Hook, for Claude Code, Codex, or both. It works in any folder, needs no project, and runs without prompts with `--agent` and `--yes`. In Codex, it also trusts the plugin's hooks after you agree.
- **Keep the plugin current.** `agboard update` moves the plugin to the version of your command and trusts the new Codex hooks again. When the plugin and the command differ, a new agent session asks you to run it.
- **Hand over a request, then approve one plan.** When you ask for work that spans several tasks, the agent puts a provisional plan on the board first, asks what it cannot decide, and then asks once for approval to start. Its tasks wait until you approve.
- **Answer questions in one place.** Questions belong to the project, and a task refers to the ones it waits on. The **Unanswered questions** band above the lanes lists every open question. You answer them one after another and send them together with **Send all**, on the board or on the phone. An agent in a conversation also asks in the chat, and the first answer, from either place, is the one that counts.
- **Moving a task no longer withdraws its question.** A question stays open until it is answered or the agent withdraws it.
- **The board starts by itself.** A command that needs the server, such as a waiting question, `wait`, or the hook, starts it in the background and opens the project's board in your browser once. It stops after 30 minutes without use. `agboard open` opens the board of the current project.

### Fixes

- The board no longer stops answering when your operating system asks whether Agent Board may use the ngrok token saved on this PC, for example after an update. Only connecting with the saved token and deleting it wait for your answer.
- After an agent reads an image or runs a command with long output, the Hook still adds the board's progress table. It used to report `hook_input_too_large` instead, and the agent had to read the board again.

### Breaking changes

- `agboard connect` is removed. `agboard setup` installs the Skill and the Hook as a plugin instead.
- `agboard update` now updates the plugin. It skips an agent that does not have the plugin and tells you to run `agboard setup`.
- `agboard state <id> pending` is removed. Agents ask with `agboard qa ask` and wait with `agboard qa wait`.
- A question that was still open in an earlier version is not carried over. When you upgrade, it disappears from its task.

### Required update steps

Before you upgrade, answer any open questions on the board.

Then update the command and install the plugin:

```sh
brew upgrade fooqoo/tap/agboard
agboard setup
```

`agboard update` is not enough this time, because the plugin is not installed yet; run `agboard setup` once. Later releases need only `agboard update`.

The Skill and the Hook that `agboard connect` installed are not removed for you. Remove the `agent-board` Skill folder and the hook entries that run `agboard hook` from your agent's settings, so the Hook does not run twice.

## v1.1.1

A release with one fix to how the board reads files that change while they are being read.

### Changes

None.

### Fixes

- The board no longer keeps showing missing or outdated tasks after another program deletes and rewrites a project's files while the board is reading them.

### Breaking changes

None.

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

The Skill and the Hook do not change, so `agboard update` is not needed.

## v1.1.0

A release with fixes for the board in Safari and on iPad, and a Skill that confirms a breakdown before it adds cards.

### Changes

- **Break a request into tasks.** When you ask an agent for work that is more than one task, the Skill now has it propose the tasks, their order, and the epic, and add them to the board only after you say yes. See [Break a request into tasks](./guide/delegate/agents.md#the-work-loop).

### Fixes

- The board keeps updating while a side panel is open.
- Dialogs are no longer drawn off to the side in Safari and on iPad.
- The board page itself no longer scrolls up or down.
- A project created with the CLI no longer shows "Project not found" when opened at once.
- An answered question on the mobile monitor no longer flashes as withdrawn.

### Breaking changes

None.

### Required update steps

Update the command:

```sh
brew upgrade fooqoo/tap/agboard
```

This release changes the Skill. Run `agboard update` to bring the installed Skill up to date; the Hook does not change. Start a new agent session afterwards so the agent loads the new Skill.

## v1.0.0

Agent Board is a local board for sharing tasks, progress, and decisions with Claude Code and Codex. The first public release brings Homebrew installation and guided agent setup to macOS.

This release mixes two stages. The board, tasks, decisions, epics, the CLI that agents use, `connect` and `update`, and the first-run welcome are generally available (GA). Docs, task listening, and the mobile monitor are in public preview, so their behavior may change in a later release. See [Feature stages](./guide/feature-stages.md) for what each stage means and the current limits. GA does not mean free of bugs or a promise that nothing will ever change.

### Changes

- **Install with Homebrew.** `brew install fooqoo/tap/agboard` installs a prebuilt, signed command with the web UI included. You do not build Agent Board from source.
- **Connect your agents.** `agboard connect` asks which agents to set up and where, then installs the Skill and the Hook for Claude Code, Codex, or both. It shows every change before it writes, backs up the files it changes, and never overwrites your own edits.
- **Keep a Hook quiet where it does not apply.** A Global Hook in a folder that is not bound to a project exits normally with no output, so the agent keeps working.
- **Update the Skill and Hook.** `agboard update` brings installed Skills and Hooks up to the version of your command, and ordinary commands tell you when they are older.
- **Answer from your phone.** The mobile monitor connects through ngrok and a passcode. (public preview)

Requires macOS 15 or later on Apple Silicon or Intel. Agent Board itself is MIT-licensed; bundled third-party components keep their own licenses, listed in `THIRD_PARTY_NOTICES.txt`.

### Fixes

This is the first public release, so there are no fixes to an earlier public version.

### Breaking changes

None. There is no earlier public release to break.

### Required update steps

A new installation needs no update steps:

```sh
brew install fooqoo/tap/agboard
cd my-project
agboard project create "My project"
agboard connect
agboard serve
```

For later releases, update the command with `brew upgrade fooqoo/tap/agboard`. When a release changes the Skill or the Hook, run `agboard update`, then review the changed Hook with `/hooks` in your agent. Read [Install and start](./guide/getting-started.md) and [Working with agents](./guide/delegate/agents.md).
