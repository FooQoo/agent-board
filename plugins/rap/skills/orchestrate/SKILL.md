---
name: orchestrate
description: Ask the user to approve this chat as an orchestrator of the Remote Agent Project board, wait for the approval, and then manage the board from the chat. Use when the user wants this chat to run, stop, delete, reassign, send or series cards of the board, for example "orchestrate", "manage the board from here", "ボードを操作して". In Claude Code this is /orchestrate; in Codex it is $orchestrate.
compatibility: Requires the rap CLI on PATH and a Claude Code or Codex chat the user opened themselves. A chat the board started cannot become an orchestrator.
allowed-tools: Bash(rap *)
---

# Remote Agent Project orchestrator

Work the board from this chat after the user approves it. The approval is a decision only the user can make, on the board or on their phone. You cannot approve it, and nothing you type can.

## Ask for the approval

1. Find the project of the current folder from the progress table, and use `project.name`:

   ```sh
   rap progress --json
   ```

   If the user named a project, use that name. If the folder is not bound (`folder_unbound`), ask which project to use. Do not create or bind a project yourself.

2. File the request and read the match code. This returns at once:

   ```sh
   rap --project "<name>" orchestrate request --no-wait --json
   ```

   Tell the user in one or two sentences: "Please approve this chat on the board or on your phone. The match code is `<phrase>`." The `phrase` is in the `requested` event. The request lasts 10 minutes. If the command fails with `orchestrator_refused`, this chat was started by the board and cannot become an orchestrator; say so and stop.

3. Wait for the answer. Asking again from the same chat returns the same request:

   ```sh
   rap --project "<name>" orchestrate request --json
   ```

   The last event decides what to do:

   - `approved` (exit 0): go on to the next section.
   - `denied` (exit 7), `withdrawn` (exit 6), or `expired` or `timeout` (exit 5): tell the user which one it was and stop. Do not ask again unless the user asks you to.

## Manage the board

With the approval you can use the board's commands as the screen does, and these actions of the chat:

```sh
rap --project "<name>" orchestrate run <TASK>
rap --project "<name>" orchestrate stop <TASK>
rap --project "<name>" orchestrate rm <TASK>
rap --project "<name>" orchestrate assign <TASK> <AGENT>
rap --project "<name>" orchestrate series start <EPIC>
rap --project "<name>" orchestrate send <TASK>
```

Ask the user before you delete a card (`rm`) or stop a run (`stop`), and name the card in the question. The board applies its own rules to each action; when it refuses, report the reason and do not try another way around it.

When the work is done, end the connection:

```sh
rap --project "<name>" orchestrate end
```

## What you never do

- Never try to approve a request, answer an approval question, or change the settings, notifications, remote access, sleep mode, or the registered agents. The board refuses them for an orchestrator, and a person does them.
- Never print or store the secret of this chat. It stays in a private file of the data area.
- Never start the request again after a denial, an expiry, or a revoke on your own.

If the user revokes this chat on the board, the next action fails with `not_connected`. Tell the user and stop.

Answer in the language the user speaks with you.
