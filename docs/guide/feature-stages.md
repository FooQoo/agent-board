---
title: Feature stages
---

# Feature stages

Every feature in Agent Board is in one of two stages: general availability (GA) or public preview. This page explains what each stage means, lists the features in each, and states the limits you should know before you rely on a preview feature. The product mixes both stages, so not every feature is GA.

## What the stages mean

| Stage | What it means | What it does not mean |
| --- | --- | --- |
| General availability (GA) | The feature works the way it is described in this guide, and we plan to keep it that way for a good while. Later changes are meant to add to it. | It does not mean the feature is free of bugs. It is not a promise of unlimited compatibility or support. |
| Public preview | The feature is published so you can try it. Its behavior and specifications may change in a later version, and the limits listed below apply. | It does not restrict what you can do with the feature or change its license. |

The stage describes how much the feature may still change. It does not say how thoroughly the feature has been tested, and a feature does not become GA just because it is used often.

## Notice in the product

A public preview feature tells you before you use it. The notice says:

> This feature is in public preview. Its behavior and specifications may change. See the documentation for current limitations.

Where you see it:

| Feature | Where the notice appears |
| --- | --- |
| [Notifications](#notifications) | The heading of the **Turn on notifications?** prompt and the **Notifications** dialog shows a **Public preview** badge, with the notice and a link to this page below it. |
| [Current spec](#reverse-spec) | The help of `agboard spec` and each of its commands says that it is a public preview. The `reverse-spec` skill says so too, when it shows you the scope. |

Features that are GA show no notice.

## Features in general availability

| Feature | Supported range | Known limits | Guide |
| --- | --- | --- | --- |
| Tasks and lanes | macOS, the board in a PC browser, viewing on remote access | An agent cannot change a task that is Done, a draft, or archived. The lane is what the agent or a person last moved it to; the board does not check whether an agent is still working. | [The board](./watch/board) |
| Acceptance conditions and history | Same | A history entry has only a time (`at`) and a reason (`reason`). | [The board](./watch/board), [Markdown file format](./reference/file-format) |
| Editing text and images | PC browser | Image size limits apply. | [Editing and image attachments](./watch/editing) |
| Archive and delete | PC browser | Only a person deletes. | [Archive](./watch/board#archive) |
| Epics and progress table | PC browser, CLI | The progress table shows the tasks in Todo and Doing; Backlog, Done, drafts, and archived tasks are left out. | [Epics and progress](./watch/epics) |
| Lamp | The board in a PC browser, and the phone screen through remote access. It shows the Claude Code and Codex chats on this computer. | It shows only chats whose hooks come from the installed plugin. Cards are kept in memory and saved only when the server stops. | [Lamp](./watch/lamp) |
| Projects and working folders | CLI, PC browser | The nearest bound folder decides which project a folder belongs to. | [CLI reference](./reference/cli#projects) |
| Saving and recovery of data | macOS | Only files with `formatVersion` 1 are supported. | [Data and backups](./operations/data) |
| Language and themes | PC, remote access | English and Japanese, and 24 themes. | [Settings](./watch/board#settings) |
| Agent CLI, JSON output, and Hook | Claude Code, Codex | The Skill comes from the installed `agboard`, and the plugin updates itself when a session starts, trusting the Codex hook as well while its definition is the one `agboard` ships. Run `agboard update` only when the automatic update could not finish or the plugin needs repair. The board never starts or stops an agent; each agent reads its tasks and reports on them with the CLI. | [Working with agents](./delegate/agents) |
| `setup` and `update` | macOS, with Claude Code or Codex found on your `PATH` and a network connection to GitHub | On a terminal both commands ask first; `--yes` agrees in advance. They depend on the plugin commands of Claude Code and Codex. | [Working with agents](./delegate/agents#set-up-your-agents), [CLI reference](./reference/cli#setup-and-update) |
| Remote access | A browser on a phone, a tablet, or another computer, through Tailscale. Below 768px wide it shows the phone screen; at 768px or wider, the same board as on the PC. | It depends on Tailscale, and the address is reachable only from your own Tailscale network. It works only while your computer is on and the server is running. | [Remote access](./watch/remote-access) |
| Planned tasks and inventory | CLI | A batch or an inventory is checked as a whole before anything is written, then applied in order; a refusal stops there and reports what was applied before it. | [Planned tasks and inventory](./delegate/inventory) |
| Project docs | The board in a PC browser, and the board through remote access at 768px or wider. Opening a document in an app on the PC works only on the PC. | A Markdown or MDX file can be up to 2 MiB, and an image up to 10 MiB. | [Project docs](./watch/docs) |
| Version planning and release documents | PC browser, CLI, and version filtering on remote access | Assigning a task to a version stays on the PC or CLI. A task counts as published only when a result records `Published: VERSION` with a link; generating a release document publishes nothing. | [Planned versions](./watch/board#planned-versions), [Version reports and theme retrospectives](./delegate/release-reports), [CLI reference](./reference/cli#plan-tasks-for-a-version) |

## Features in public preview

### Notifications {#notifications}

A phone that has the board on its Home Screen can receive notifications for results, history additions, and periodic summaries, and you can choose which kinds are sent from **Notification settings**. Its behavior and specifications may change.

- **Supported range:** a phone with the board added to its Home Screen through remote access (iPhone Safari Home Screen app and Android Chrome), and **Notification settings** on PC and phone browsers.
- **Limits:** notifications are sent only while the remote connection is up and this computer is running. Nothing is sent while the connection is paused or the computer is off. Turning notifications on in a regular iPhone Safari tab is not supported until the board is added to the Home Screen.
- **Guide:** [Notifications in the app](./watch/remote-access#notifications).

### Current spec {#reverse-spec}

A chat you open yourself writes the current spec of one feature from its code and tests at one commit, with the `reverse-spec` skill and the `agboard spec` commands, and saves it as the feature's `SPEC.md` in the Docs when you tell it to. Its behavior, the commands and their options, and the format of the draft and the output may change.

- **Supported range:** Claude Code and Codex chats you open yourself, in a project folder inside a git repository, and the `agboard spec` commands of the CLI.
- **Limits:** only committed files are read; uncommitted changes and files the scope leaves out are not. The draft is review material, and a statement marked unverified was not confirmed in the code.
- **Guide:** [Write the current spec of a feature from its code](./delegate/agents#reverse-spec), [CLI reference](./reference/cli#spec-scope).

## Related

- [Install and start](./getting-started)
