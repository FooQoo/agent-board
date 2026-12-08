---
name: orchestrate
description: Ask the user to approve this chat as an orchestrator of the @@name@@ board, wait for the approval, and then manage the board from the chat. Use when the user wants this chat to run, stop, delete, reassign, send cards of the board or start an epic's run, for example "orchestrate", "manage the board from here", "ボードを操作して". In Claude Code this is /orchestrate; in Codex it is $orchestrate.
compatibility: Requires the @@command@@ CLI on PATH and a Claude Code or Codex chat the user opened themselves. A chat the board started cannot become an orchestrator.
allowed-tools: Bash(@@command@@ *)
---

# @@name@@ orchestrator

Work the board from this chat after the user approves it. The approval is a decision only the user can make, on the board or on their phone. You cannot approve it, and nothing you type can.

## Ask for the approval

1. Find the project of the current folder from the progress table, and use `project.name`:

   ```sh
   @@command@@ progress --json
   ```

   If the user named a project, use that name. If the folder is not bound (`folder_unbound`), ask which project to use. Do not create or bind a project yourself.

2. File the request and read the match code. This returns at once:

   ```sh
   @@command@@ --project "<name>" orchestrate request --no-wait --json
   ```

   Tell the user in one or two sentences: "Please approve this chat on the board or on your phone. The match code is `<phrase>`." The `phrase` is in the `requested` event. The request lasts 10 minutes. If the command fails with `orchestrator_refused`, this chat was started by the board and cannot become an orchestrator; say so and stop.

3. Wait for the answer. Asking again from the same chat returns the same request:

   ```sh
   @@command@@ --project "<name>" orchestrate request --json
   ```

   The last event decides what to do:

   - `approved` (exit 0): go on to the next section.
   - `denied` (exit 7), `withdrawn` (exit 6), or `expired` or `timeout` (exit 5): tell the user which one it was and stop. Do not ask again unless the user asks you to.

## Manage the board

With the approval you can use the board's commands as the screen does, and these actions of the chat:

```sh
@@command@@ --project "<name>" orchestrate run <TASK>
@@command@@ --project "<name>" orchestrate run-epic <EPIC>
@@command@@ --project "<name>" orchestrate stop <TASK>
@@command@@ --project "<name>" orchestrate rm <TASK>
@@command@@ --project "<name>" orchestrate assign <TASK> <AGENT>
@@command@@ --project "<name>" orchestrate send <TASK>
```

Ask the user before you delete a card (`rm`) or stop a run (`stop`), and name the card in the question. The board applies its own rules to each action; when it refuses, report the reason and do not try another way around it.

### Cards of a planned epic

The cards of a planned epic run together in the epic's run, so the board refuses `orchestrate run` for one of them with `epic_run_required` and names the epic. Tell the user, and offer to start the epic's run instead:

```sh
@@command@@ --project "<name>" orchestrate run-epic <EPIC>
```

It starts the run as the **Run epic** button on the board does, or continues a stopped run, with the same checks. Start it when the user asks you to run the epic or agrees to your offer. When the board refuses it (a run already going, a run that waits for an earlier version, nothing left to run, or no agent that can run the cards), report the reason. `--agent <AGENT>` runs it with another agent only when the user named that agent. The epics `BUG` and `ENHANCEMENT` only sort cards: their cards, and cards outside an epic, run as usual.

`--force` runs such a card alone, as an exception:

```sh
@@command@@ --project "<name>" orchestrate run <TASK> --force
```

Use `--force` only when the user has explicitly told you to run that card alone, naming the card. An approval of this chat, a general go-ahead such as "run the cards" or "carry on", or your own judgment that it would help is not such an instruction. If you are unsure, ask the user first. A run you started with `--force` continues later with `orchestrate run <TASK>` alone.

## Ask the user in this chat

Once approved, ask your own questions in this chat, not on the board: do not file them with `message ask`. Use the chat's choice question: AskUserQuestion in Claude Code, with 2 to 4 choices and your recommendation first. An agent with no choice question, such as Codex, writes the question and its choices in the reply and ends the turn. This covers permission, confirming `rm` or `stop`, and a question that ends a report.

The questions of the agents of the cards stay on the board, and the user answers them there. Do not relay them to this chat and never answer them. The approval request above also stays on the board.

When the work is done, end the connection:

```sh
@@command@@ --project "<name>" orchestrate end
```

## What you never do

- Never try to approve a request, answer an approval question, or change the settings, notifications, remote access, sleep mode, or the registered agents. The board refuses them for an orchestrator, and a person does them.
- Never print or store the secret of this chat. It stays in a private file of the data area.
- Never start the request again after a denial, an expiry, or a revoke on your own.

If the user revokes this chat on the board, the next action fails with `not_connected`. Tell the user and stop.

Answer in the language the user speaks with you.
