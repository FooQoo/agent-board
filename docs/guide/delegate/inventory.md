---
title: Planned tasks and inventory
---

# Planned tasks and inventory

An agent that has planned a piece of work registers all of its tasks in one call, and while it works it takes stock of the tasks in progress every so often, again in one call. This keeps the board close to the real state of the work without asking the agent to stop for it.

The flow has three commands:

1. `agboard add --batch` registers the tasks that were planned.
2. `agboard ls` reads the tasks.
3. `agboard inventory` updates many tasks at once: lanes, run states, text, planned versions, and work notes.

The plugin's hook reminds the agent to take stock about every 30 minutes.

## Register planned tasks {#add-batch}

Write the planned tasks as JSON, then pass the file, or `-` for standard input:

```sh
agboard --project "My project" add --batch tasks.json --actor ai
```

The file holds `{"tasks": [...]}` or a bare array. Each task has a `title` and may have:

| Field | Meaning |
| --- | --- |
| `description` | The task's Markdown description |
| `acceptance` | A list of acceptance conditions |
| `assignee` | `ai` or `human`; `ai` when left out |
| `epic` | The EPIC-ID of the epic to put the task in |
| `backlog` | `true` to create the task in the Backlog, for a plan that must not be started yet |
| `plannedVersion` | A version listed in the project |
| `releaseVersion` | `true` to plan the task for the project's release version |

```json
{
  "tasks": [
    {
      "title": "Add the export button",
      "acceptance": ["The button downloads a CSV file", "The docs describe the export"],
      "epic": "EXPORT"
    },
    { "title": "Write the release note", "releaseVersion": true }
  ]
}
```

The tasks are created in order. The JSON is checked before anything is written. If the board refuses one task, it stops there and reports the tasks it created before it.

## Read the tasks {#ls}

```sh
agboard --project "My project" ls --json
agboard --project "My project" ls --column doing
agboard --project "My project" ls --release-version
```

`ls` filters by lane (`--column`), run state (`--state`), epic (`--epic`), and planned version (`--version`, `--release-version`, `--unplanned`). See the [CLI reference](../reference/cli) for every option.

## Take stock {#inventory}

Send the updates as JSON to `agboard inventory`:

```sh
agboard --project "My project" inventory --file updates.json --actor ai
echo '{"items":[{"id":12,"lane":"done","history":"Merged."}]}' | agboard --project "My project" inventory --file - --actor ai
```

The file holds `{"items": [...]}` or a bare array. Each item names a task by `id` and may set:

| Field | Value |
| --- | --- |
| `lane` | `backlog`, `todo`, `doing`, or `done` |
| `state` | `idle`, `running`, or `paused` |
| `title` | The new title |
| `description` | The whole TASK.md text |
| `plannedVersion` | A version name, or `null` to remove the plan |
| `history` | A work note to append |

How the board applies the items:

- The items are applied in order.
- Within an item, the text, planned version, and work note come first, then the lane, then the run state.
- A move to Done comes last and takes no run state, because a task that moves is idle.
- The JSON and the task IDs are checked before anything is written. If one item is refused, the board stops there and reports what it applied before it.

The usual rules still apply: an agent cannot change a draft or a Done task, and a task reaches Done only when its acceptance conditions are met (see [When a card is done](./agents#when-a-card-is-done)).

## The 30-minute reminder {#reminder}

When a project has tasks in Doing, the hook that runs after an agent's tool use adds an `AGBOARD_INVENTORY` reminder about every 30 minutes. It lists the tasks in Doing and asks the agent to take stock in one `inventory` call at its next natural pause. It does not ask the agent to stop or change its current work, and it never blocks.

- Hooks run on the agent's events, not on a clock. The reminder comes with the first tool use after 30 minutes have passed.
- The time is kept per project and shared by every chat, so two chats that work on the same project are not both asked.
- The first time the hook sees a project, it only starts the clock.
- An `agboard inventory` call restarts the 30 minutes.
- Every task in Doing is covered, whether or not it is planned for a version.

## Related

- [Working with agents](./agents)
- [Epics and progress](../watch/epics)
- [CLI reference](../reference/cli)
