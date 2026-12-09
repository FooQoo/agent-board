---
title: Data and backups
---

# Data and backups

Agent Board keeps everything as plain files in one folder on your machine. This page shows where they are, how projects and folders are registered, how to give agents access to the folder, and how to back it up.

## Where the data lives

The default data folder is `.agent-board/` directly in your home directory:

| OS | Default folder |
| --- | --- |
| macOS | `~/.agent-board/` |
| Windows | `%USERPROFILE%\.agent-board\` |

Set `AGBOARD_HOME` to use another data folder. An empty value counts as unset. The CLI, server, hooks, and `agboard setup` must use the same folder to share a board.

```text
.agent-board/
  bindings.json          folder registrations (machine-specific)
  agboard.db             each project's name and counters, every task's state, the app's own settings, and records of runs
  agboard.db.objects/    larger documents stored with those records
  agboard-logs/          raw output of the agent processes the board started
  worktrees/             git worktrees the board makes for runs
  providers.json         external ACP providers you registered (optional)
  agent-policy.json      optional limits on what runs may do (optional)
  serve.json             how the CLI finds a running agboard serve
  serve.log              output of a server started in the background
  autostart.lock         keeps commands from starting two servers
  autostart.paused       left by agboard stop; the hook does not start a server
  plugin-update/         lock and record of the automatic plugin update, per agent
  shared/
    workspace.json
    projects/<project-id>/
      README.md
      docs/
        README.md
      tasks/<task-id>/
        TASK.md
        assets/
      epics/<EPIC-ID>/
        EPIC.md
        assets/
      qa/Q-<n>/
        attachments/
        attachments/
```

The files are plain Markdown and JSON. What each file must contain is described in [Markdown file format](../reference/file-format). A task's state, an epic's state, a message, and a project's agents and connections are not files but rows in `agboard.db` (see below). `workspace.json` must declare its version (`formatVersion: 2`), and every other JSON file `formatVersion: 1` (or 2 where a page says so); a file with any other version is unsupported: the application reports it and leaves the file unchanged. It never migrates, falls back to, deletes, or resets old data.

The app's own settings are rows in `agboard.db`, not files. The language and color theme you chose in **Settings** apply to every browser on this PC and to remote access, and the same database keeps the notification settings, the remote access settings, the sleep mode of each project, and whether you have seen the first-run guide. The app writes them, so do not edit the database by hand. They are outside `shared/`, so they are not part of a project's files.

The agents of each project are stored in `agboard.db`, in the project's `agents` document. Each agent has an ID (`A-1`, `A-2`, and so on), a name, an optional `tool` (`codex`, `claude-code`, or `external:<id>` for a registered provider), `roles` (`planning` and `execution`, each true or false), and `maxSessions`, the number of runs the agent may have at once (default 3). You change them in **Settings** → **Agents**, not by hand; see [Register agents](../delegate/agents#choose-the-tool). The project's `connections` document lists the connections the board opens for its runs and for approved chats, never a secret, only its digest; the app writes it, so do not edit it. Both documents go with a backup of `agboard.db`, not of `shared/`. Emptying a project keeps its agents and connections; deleting the project removes them.

`agboard.db`, `worktrees/`, and `agboard-logs/` are machine-local. `agboard.db` holds each project's name, its next task and question numbers, its release version, the state of every task (lane, assignee, run state, position, draft and archive flags, epic, results), the state of every epic (name, color, draft flag, attachments), every message (the questions, answers, and requests), each project's agents and connections, and the app's own settings, so a backup of `shared/` alone is incomplete: copy `agboard.db` together with `shared/` after `agboard stop`. With its `.objects/` folder it also holds what the board knows about each run (the queue, the attempts, and why a run stopped); `worktrees/` holds the git worktrees it creates so that runs do not share files, and `agboard-logs/` holds the raw output of the agent processes. Do not edit them. `providers.json` lists the external ACP providers you registered with [`agboard provider`](../reference/cli#provider), and `agent-policy.json`, when you create it, changes what a run may do, including turning off [automatic recovery](../delegate/agents#automatic-recovery).

The messages are the questions agents asked, with the answers given, and the requests you sent to agents. Each message is stored in `agboard.db`, and only its images are files, in `attachments/` of a folder such as `qa/Q-12/` in the project; a message without images has no folder. Questions and requests share one numbering, so an ID such as `Q-12` is either a question or a request. A task refers to questions from the `questions` list in its `TASK.md`. Read them with `agboard message ls` and `agboard message show`; there is no file to edit by hand. See [Decisions](../delegate/decisions).

An epic or task record that holds `"draft": "ai"` is invalid: the board reports it and leaves it out. A task record is reported under the label `projects/<project-id>/tasks/<task-id>/task.json`, and an epic record under `projects/<project-id>/epics/<EPIC-ID>/epic.json`; those labels name database records, not files.

Each project's `docs/` folder holds your own Markdown documents, which you read and edit from **Docs** in the board header menu. Agent Board creates the folder with a short `README.md` and an empty `docs/release/` folder (an existing project gets `docs/release/` the first time you add or generate a version), but it does not treat the files as board data: changing them never changes the board, with one exception: the `*.md` files directly inside `docs/release/` are the project's list of versions (`v1.8.0.md` lists `v1.8.0`), so adding or removing one changes that list. See [Project docs](../watch/docs).

Agent Board checks task ownership when supported CLI operations save a task. These checks do not prevent a program with OS write access from changing `TASK.md` or other shared files directly. They are coordination checks, not filesystem access controls.

## Projects and folders

Most commands name the project with `--project NAME`. A project keeps its ID when you rename it, so folder registrations, tasks, and history follow the new name.

```sh
agboard project create "My project"
agboard project ls --json
agboard --project "My project" project rename "Website launch"
```

Update the name in commands that pass `--project` explicitly; folder-based progress and hooks keep resolving the same project. `project rm` deletes the named project, its tasks, and its `docs/` folder, asks for a person's confirmation, and is unavailable to agents.

### Register a folder

`agboard progress` and hooks use the nearest registered project folder when you do not pass `--project`. `project create` also registers the current working folder. Use `--folder` for another existing folder, or `project bind` for an existing project:

```sh
agboard project create "Website launch" --folder ./website
agboard project bind "My project"
agboard project bind "My project" --folder ./docs
```

A folder belongs to one project; several folders can belong to the same project. Commands in subfolders use the nearest registered ancestor. A missing or broken registration returns an error instead of guessing another project; other commands never infer a project from the browser or from another agent.

Registrations live separately in `bindings.json` in the data folder and contain machine-specific paths. Keep that file for a same-machine backup if you want to; use `project bind` to register the right folders on another machine. Do not commit it or place it inside the shared project files.

## Set up the shared folder

`agboard setup` prepares the data folder for Codex and Claude Code, and installs the Agent Board plugin (see [Working with agents](../delegate/agents#set-up-your-agents)). It needs no project. For the data folder it does the following:

- creates the data folder and its `shared/` folder;
- adds the data folder to `sandbox_workspace_write.writable_roots` in Codex's `config.toml`, in `$CODEX_HOME` or `~/.codex`;
- writes `rules/agboard.rules` in the same Codex folder, so that Codex runs `agboard` without asking, unless the file exists already;
- adds the data folder to `permissions.additionalDirectories` in Claude Code's `settings.json`, in `$CLAUDE_CONFIG_DIR` or `~/.claude`.

```sh
agboard setup --agent all --dry-run
agboard setup
```

`--dry-run` prints the planned changes and changes nothing. `--json` prints the same result as machine-readable JSON. A dry run prints output like this (`<home>` stands for your home directory, and `X.Y.Z` for the version):

```text
Dry run: nothing was installed, created, or changed.
Data directory: <home>/.agent-board
Shared folder: <home>/.agent-board/shared
Codex: planned
  plugin: install version X.Y.Z from https://github.com/FooQoo/agent-board.git at vX.Y.Z
  planned <home>/.codex/config.toml
    - add "<home>/.agent-board" to sandbox_workspace_write.writable_roots
  planned <home>/.codex/rules/agboard.rules
    - allow the agboard command (prefix_rule)
Claude Code: planned
  plugin: install version X.Y.Z from https://github.com/FooQoo/agent-board.git at vX.Y.Z
  planned <home>/.claude/settings.json
    - add "<home>/.agent-board" to permissions.additionalDirectories
```

Setup keeps every existing setting and changes only the arrays above. Before it changes an existing settings file, it writes a backup next to that file, named `<file>.agboard-backup…`. The backup holds your original settings, so keep it out of shared folders. Running setup again changes nothing, and each file is reported as `unchanged`. If a settings file cannot be read or has the wrong shape, setup writes nothing at all and names the file.

Setup changes Codex's `config.toml` only when `sandbox_mode` is `"workspace-write"` and no permission profile (`default_permissions`, `permissions`, `profile`, or `profiles`) is set. Otherwise it leaves the file as it is and shows the manual step; the plugin is still installed. Setup never changes `sandbox_mode` itself. With `sandbox_mode = "danger-full-access"`, Codex already reaches every folder, so setup writes neither the permission nor the rule file.

Setup is a step that you run; do not ask an agent to run it during normal work. Project or managed settings can still limit access to the folder, so confirm it in a new session.

## Back up and restore

Stop the server with `agboard stop`, and stop agents and editors writing to the files, before backing up or restoring. Copy `agboard.db`, `agboard.db.objects/`, and the whole `shared/` folder together. `shared/` keeps your plans, bodies, and history; `agboard.db` keeps each project's name and numbering, every task's state (lane, assignee, results, and so on), each project's agents and connections, the app's own settings (language and color theme among them), and what the board knows about runs, and a project folder is not read without its row in the database. Copy them while the server is stopped, so the database has no `agboard.db-wal` file in use. Restore all of them to the same location before restarting the server and agents.

Keep the data folder on a local disk. Sharing it through a sync tool such as Dropbox or iCloud Drive, or keeping it on a network drive, is not supported: the database can be damaged when two machines write it. To use the board from another device, use [remote access](../watch/remote-access).

Copying `shared/` alone does not include the language and color theme, because they are in `agboard.db`. Copy `agboard.db` as well to keep them.

## Next

- [Working with agents](../delegate/agents): set up an agent to use this folder.
- [Troubleshooting](./troubleshooting): a project or folder that cannot be found.
