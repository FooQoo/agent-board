---
title: Lamp
---

# Lamp

Lamp shows what the Claude Code and Codex chats on this computer are doing right now: which ones are at work, which ones wait for you, and which ones are done. Glance at it to see where you are needed, without switching between chat windows.

Lamp only watches. It never starts, stops, or answers a chat.

![Lamp with two chats waiting for you in yellow, one done in green, and two at work in dark blue](../../images/guide/lamp.png){.screenshot}

## Open Lamp

- **On the PC:** choose **Lamp** in the header menu of the board.
- **On a phone:** tap **Lamp** in the bottom bar (**Board | Lamp | Archive | Settings**). On the phone, Lamp works through [remote access](./remote-access).

Chats appear once the Agent Board plugin is installed (see [Set up your agents](../delegate/agents#set-up-your-agents)). The plugin's [Lamp hook](../delegate/agents#lamp-hook) reports each chat's events to the board server; if no server is running, the hook starts one.

## Read a card

Each card is one chat. The large text is the chat's name, or its folder while the chat has no name.

| Color | The chat | The small line says |
| --- | --- | --- |
| Yellow | waits for you | `Allow Bash?` when it wants to use a tool, `Needs your reply` for anything else |
| Green | is done | `Interrupted` if you stopped it |
| Dark blue | is at work | the tool it uses, or `Thinking`, and the subagents that are running |

A subagent that needs your permission turns its chat yellow too, and the card names it, for example `Plan: Allow Write?`.

The times on a card:

- **1m ago**: how long ago the chat stopped.
- **Total 26m**: the time since you made the request, including the time it waited. It stands still once the chat is done.

## Order and size

The cards share the whole screen.

- Chats that wait for you come first, the one that has waited longest at the front. Chats that are done follow, the most recent first.
- A chat that stopped within the last five minutes comes before chats that stopped earlier.
- Chats at work are smaller, at the bottom, in order of name.
- In each of these, the chats of the project you have open come first. A chat belongs to a project when its folder is inside a folder bound to that project.

A stopped card is bright for five minutes. Then it keeps its color in the text only, on a dark background, so the chats that just stopped stand out.

## When cards leave

- When the chat's session ends.
- One hour after the last news from a chat that is done.
- Six hours after the last news from any other chat.

A subagent that sends no news for 30 minutes is no longer counted.

The board keeps its cards in memory. When the server stops, it saves them to `lamp-board.json` in the data area, and the next server reads them back if they were saved within the last ten minutes.

## Hide a card

Press the **×** in the top right corner of a card. The card is hidden on this device only, until the chat's state changes, so a chat that needs you always comes back. To see the hidden cards again, press **Show 1 hidden** below the cards.

A chat that was closed by force cannot report that it ended. Hide its card with **×**; it leaves by itself six hours after its last news.

Hidden cards are kept in this browser's storage and never sent to the server.

## Privacy {#privacy}

| Reaches the board | Never leaves the hook |
| --- | --- |
| The chat's name, or its folder's name | Your prompts and the agent's answers |
| The state, and the name of the tool in use | Commands, file contents, and other tool input and output |
| The kinds of the subagents that run | What the subagents were asked to do |

Only programs on this computer can send events to the board. Through remote access, Lamp is read-only and needs the same passcode as the board. A chat's name can say what you work on; keep that in mind when others can see the screen.

## Related

- [Working with agents](../delegate/agents)
- [Remote access](./remote-access)
- [Troubleshooting](../operations/troubleshooting)
