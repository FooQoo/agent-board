# Agent integration

Coding agents such as Claude Code and Codex use Agent Board through the Agent Board plugin: Skills that tell them how to work with the board, and hooks that run on the agent's own events. The board never starts, stops, or supervises an agent. An agent reads its tasks with the `agboard` command and reports on them itself, and it asks the user anything it needs in its own chat.

This page explains each piece and how `agboard setup` installs it. The user-facing workflow is in [Working with agents](../../guide/delegate/agents.md), and the JSON an agent receives is in [Hook and progress output](../reference/agent-output.md).

## How the pieces fit together

```mermaid
flowchart LR
    Agent["Agent chat"] -->|"agboard commands"| Board[("Board data")]
    Agent -->|"SessionStart,<br/>PostToolUse"| Hook["agboard hook"]
    Hook -->|"progress table,<br/>inventory reminder"| Agent
    Agent -->|"chat events"| Lamp["agboard lamp hook"]
    Lamp -->|"state only"| Server["Lamp board<br/>in serve"]
```

| Piece | Lives in | Job |
| --- | --- | --- |
| Skill `agboard` | `src/skills/main.md` and `src/skills/topics/`, printed by `agboard skills`; the plugin's `SKILL.md` only runs that command | Judgment: how to choose work, report progress and results, plan in the Backlog, and respect drafts and Done tasks. |
| Skill `remote` | `plugins/agboard/skills/remote/SKILL.md` | Hands the user the phone address and passcode from `agboard --project "<name>" show remote --json`; starts nothing. |
| Skill `return` | `src/skills/topics/return.md`, printed by `agboard skills return` | Saves the outcome of an ordinary chat on an existing card as one result with `result return`, then goes back to the chat. |
| Skill `reverse-spec` | `src/skills/topics/reverse-spec.md`, printed by `agboard skills reverse-spec` | Writes the current spec of one feature from its code and tests at one commit (public preview). |
| Progress hook | `agboard hook` (`src/agent/hook.rs`) | Adds the current progress table to the agent's context at session start and after tool calls. |
| Progress table | `src/business/progress.rs` | The list of workable tasks, shared by `agboard progress` and the hook. |
| Inventory reminder | `src/agent/inventory.rs` | About every 30 minutes, asks the agent to take stock of the tasks in Doing with one `agboard inventory` call. |
| Lamp hook | `agboard lamp hook` (`src/agent/lamp/`) | Sends the state of each chat to the [Lamp](./server-and-ui.md#lamp). Prints nothing. |

A typical loop: the hook shows the progress table, the agent reads only the `EPIC.md` and `TASK.md` it needs, clarifies an unclear title with `agboard edit --title` while keeping the original request, moves the task to Doing and reports Running, records a decision that matters later, checks the acceptance conditions off, and records the final result, after which automatic Done finishes the task. When the agent needs the user, it asks in its chat; the CLI help says so in its rules ("The board takes no questions: ask the user in your chat."). Title refinement is a Skill instruction, not a server feature.

History keeps decisions and their grounds. A state change carries its decision in the `--reason` of `mv` or `state`; a decision that changes no state but matters later is added once with `history add`. Reading the list and `result add` add nothing. The body keeps the plan and concise verification results, and images can be attached when visual proof helps.

A request for many tasks becomes a plan. For a request for the plan only, the Skill creates the epic and its tasks in the Backlog; a whole plan can be created in one call with `agboard add --batch` (see [Planned tasks and inventory](../../guide/delegate/inventory.md)). Backlog tasks reach Todo only by a send: a person sends them, or the agent does when the user told it to. For a request to carry out the work, the Skill creates ordinary Todo tasks and works in the epic's order. Apart from the Backlog fence and `human_only` on an agent's forced send, the CLI does not enforce these Skill rules.

The Skill gives `BUG` and `ENHANCEMENT` a fixed body: they are ongoing classification epics, not per-feature plans. Their bodies are the topics `bug-epic-template` and `enhancement-epic-template` of `agboard skills`. After a one-time initialization in the board's language, plans and outcomes go on tasks only. This is a Skill rule, not a server-side restriction.

## The progress table and the hook {#progress-table-and-hook}

The progress table lists Todo and Doing tasks, grouped by epic in `waves` order, with each task's ID, title, owner, run state, acceptance counts, and the paths of its `EPIC.md` and `TASK.md`. It never includes bodies or history.

`nextTasks` (`next_tasks` in `src/business/progress/next.rs`) names up to three AI tasks to pick up now:

1. Stalled tasks (`why: stalled`): a Running AI task in Doing whose latest history entry, or run-state change, is older than 30 minutes (`STALE_RUNNING_MINUTES`).
2. The other startable Doing tasks (`resume`).
3. Startable Todo tasks (`next_in_epic`).

A Todo task is held back while a task of an earlier wave of its epic is not Done (archived tasks are ignored), except in the open-ended `BUG` and `ENHANCEMENT` epics, whose cards keep no order. Other dependencies are prose in `EPIC.md` and are not evaluated. Backlog tasks, drafts, and archived tasks are never listed in `nextTasks`. `--include-done <COUNT>` adds the most recently completed tasks (`Include` in `src/business/progress/types.rs`); the default adds nothing.

The hook identifies the project from the nearest bound ancestor of the input `cwd` (or the process folder), never from a session ID. It never selects every project when the folder is unbound, and never falls back to a parent when the nearest binding is broken. The table carries the board's saved language as `locale` whenever one is saved (see [Language of agent text](#language-of-agent-text)). The hook returns the table as `AGBOARD_PROGRESS` JSON in `hookSpecificOutput.additionalContext`, or an `AGBOARD_ERROR` such as `bound_project_missing`.

### Where it is registered

The plugin registers `agboard hook --agent <agent>` without a project name:

| Agent | Events | File |
| --- | --- | --- |
| Claude Code | SessionStart (`startup`, `resume`, `clear`, `compact`), PostToolUse, PostToolUseFailure | `plugins/agboard/hooks/claude.json` |
| Codex | SessionStart (`startup`, `resume`, `clear`, `compact`), PostToolUse | `plugins/agboard/hooks/codex.json` |

Any other event name in the input makes the hook print nothing. Codex runs a plugin's hooks only once they are trusted; `agboard setup` and `agboard update` trust them (see [Setup and update](#setup-and-update)).

### How it behaves

- **Never blocks.** The hook only adds context. It never returns a decision that holds the agent up, and when the table cannot be produced it says so in `AGBOARD_ERROR` and leaves the tool result as it was.
- **Limits.** The table is limited to 256 KiB of UTF-8 (`MAX_PROGRESS_BYTES` in `src/agent/board_context.rs`) and a run to 10 seconds. Over the limit the hook reports `context_too_large`; it never cuts the table short. Codex's `additionalContextLimit` is set to 0 so the hook enforces its own limit.
- **When it adds context.** At SessionStart the hook always adds the table. After that, PostToolUse and PostToolUseFailure add it only when the board `version` changed or a reminder appeared that the session has not been shown (a reminder is identified by its rule, task, and epic). Otherwise the hook prints nothing. The last delivered `version` and reminder keys are kept per session in the `app_hook_sessions` table of `agboard.db` (`src/agent/hook_state.rs`); a session start prunes rows not written for seven days. A call with no `session_id`, or with no `agboard.db` yet, always gets the table and keeps no state. Errors are always shown.
- **Input.** The hook reads its input to the end, whatever its size, and takes only `hook_event_name`, `cwd`, and `session_id`. The tool input and result are skipped, never kept or passed on.
- **Server.** When the hook found a board, the command starts the server in the background if none runs, without waiting, unless `agboard stop` paused that or `AGBOARD_AUTOSTART=0` is set (see [Server and web UI](./server-and-ui.md#how-a-command-starts-a-server)). This keeps automatic Done working while an agent only edits files.
- **Safety.** Commands are fixed; nothing is built from task text or tool input. The hook changes no board file and never calls agent tools. Paths appear only in local CLI and hook output, never in remote JSON.

Agents make no board-dependent changes until the table can be read, and they read a fresh table after context compaction.

### Nudge rules {#nudge-rules}

A nudge reminds an agent of something it tends to forget. One registry, `RULES` in `src/business/progress/nudge/rules.rs`, gives the `reminders` of the [progress table](../reference/agent-output.md#progress-table), so every reminder reaches the agent through the hook. A rule is one entry with these fields:

| Field | Values |
| --- | --- |
| `id` | A stable kebab-case name. It is the `rule` of every reminder the rule gives. |
| `area` | What the rule is about: `Record`, `Acceptance`, `RunState`, or `Epic`. |
| `kind` | `Definite` for a violation the rule verified, `Check` for a trigger the agent judges. |
| `check` | A function over `Facts` (the progress table, the clock, and the language) that returns zero or more `Finding`s: a text and, when it applies, a `task_id` or `epic_id`. |

The text of every reminder follows the `locale` of the progress table: with `"ja"` the sentences are Japanese, otherwise English. A rule picks its sentence with `Facts::lang`, so a new rule gives both languages. The `rule` and `kind` values, commands, IDs, and JSON keys stay as they are. The error text of a hook failure (`AGBOARD_ERROR`) stays English.

The rules:

- **`final-result`** (Record, Definite). A task listed in `finalResultMissing` (all conditions met, no final result) gives a reminder asking for `result add <id> --final`.
- **`conditions`** (Acceptance, Check). An AI task in Doing has a recorded final result but fewer conditions done than it has: record the verification and set the conditions done in `TASK.md`.
- **`epic-close`** (Epic, Definite). An entry of `epicsToClose` (an epic other than `BUG` and `ENHANCEMENT` whose tasks are all Done and whose `EPIC.md` body still has an unchecked `- [ ]`): verify the reference conditions and record the outcome.
- **`stale-running`** (RunState, Check). An AI task has been Running with no history entry or run-state change for 30 minutes. If the agent is working on it, it continues and records progress with `agboard history add`; if not, it pauses the task with `agboard state <id> paused`. This is the only case where an agent pauses a task, and it doubles as the periodic progress note: a note recorded earlier restarts the 30 minutes.
- **`lane-review`** (RunState, Check). No card has changed lane for 30 minutes (`LANE_REVIEW_MINUTES` in `src/business/progress/nudge/state_rules.rs`), and Doing holds a card that is not Running or Todo holds an AI card. One reminder lists the cards and says what to do with each group. A card whose latest history entry is later than the last lane move counts as reviewed and is left out until the next lane move. Drafts and Backlog cards never count.
- **`next-task`** (RunState, Check). `nextTasks` has an entry that is not stalled and no AI task is Running: pick up the first one.

#### Add a rule

1. Add a function `fn(&Facts) -> Vec<Finding>` and an entry to `RULES` in `src/business/progress/nudge/rules.rs`. Keep the list in the order the reminders should appear.
2. Add cases to `src/business/progress/nudge/cases.rs`: at least one where the rule triggers and one where it does not. `every_rule_has_cases` fails without both, and `every_case_gives_the_expected_result` runs them all.
3. Add the rule to the list above, here and in the Japanese page. `the_rule_list_of_the_docs_names_every_rule` fails when a rule id is missing from either.
4. If the rule belongs to a command or a progress field, replace its `NoRule` in `src/cli/nudge_coverage.rs` with `Rules(&["your-rule"])`.

#### When you add a feature

Every `agboard` command and every top-level field of the progress table is listed in `src/cli/nudge_coverage.rs`, mapped to the rules that watch what it creates or to `NoRule("reason")`. The tests derive both lists from the code (the clap command definition and the serialized progress table), so adding a command or a field fails them until you decide whether the new feature creates something an agent could forget. If it does, add a rule as above; if not, record `NoRule` with the reason.

## The inventory reminder {#inventory-reminder}

While a project has tasks in Doing, PostToolUse also adds an `AGBOARD_INVENTORY` reminder about every 30 minutes (`EVERY_SECONDS` in `src/agent/inventory.rs`). It lists the Doing tasks and asks the agent, at its next natural pause and without stopping its work, to read them with `agboard --project <name> ls --json` and send every update in one call to `agboard --project <name> inventory --file -`. The text is in [Inventory reminder](../reference/agent-output.md#inventory-reminder), and the command in [Planned tasks and inventory](../../guide/delegate/inventory.md).

- **Event-driven.** Hooks run on agent events, not on a clock, so the reminder comes with the first tool use after the 30 minutes. SessionStart never carries it.
- **One clock per project.** The time is one row of `app_hook_sessions`, keyed `inventory:<projectId>` and shared by every session. `claim` takes the row atomically, so when two chats work on the same project only one is asked.
- **First sighting.** The first time a project is seen only starts the clock.
- **Restart.** A successful `agboard inventory` restarts the 30 minutes (`taken`).
- **Scope.** Every Doing task counts, whether or not a release version is set.
- **Quiet failure.** A missing database or a failure to read or write the row means "not due".
- **With the table.** When the table also has news, the reminder follows it in the same context; otherwise the reminder is the whole context.

## The Lamp hook {#lamp-hook}

`agboard lamp hook --agent claude|codex` sends the state of each chat to the Lamp board of the running server. The screen is described in [Lamp](../../guide/watch/lamp.md), and the server side in [Server and web UI](./server-and-ui.md#lamp).

The plugin registers it with `"async": true` on the chat events, beside the progress hook where both use an event:

- **Claude Code.** UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, PermissionRequest, PermissionDenied, Notification, Elicitation, SubagentStart, SubagentStop, Stop, StopFailure, Interrupt, and SessionEnd.
- **Codex.** UserPromptSubmit, PreToolUse, PostToolUse, PermissionRequest, SubagentStart, SubagentStop, Stop, Interrupt, and SessionEnd.

SessionStart is not used, because an opened chat makes no card yet.

Each agent translates its own payload into one shared set of signals (`Agent` and `Signal` in `src/agent/lamp/contract.rs`); `claude.rs` and `codex.rs` hold what is particular to each. A signal belongs to the contract only if every supported agent can tell it, so a card means the same whichever agent it comes from. The contract test at the end of `src/agent/lamp/mod.rs` gives each agent a sample of every signal. To add an agent, implement the trait, list it in `ALL`, and give the test its samples.

What the hook does:

- **Reads little.** A `Reading` holds the session ID, the folder, the subagent the event happened in, and the signal. It has no room for prompts, answers, commands, or tool input, so none can reach the board.
- **Sends little.** The event names the source, the session, the folder's last part (a Claude Code worktree counts as its repository), the state, a tool name (an MCP tool by its server), and the subagent ID and type. The chat's name is looked up only on infrequent signals: Claude Code gives it in the payload or the transcript, and Codex in its `session_index.jsonl` (`src/agent/lamp/records.rs`). When that format changes, the board shows the folder instead.
- **Never blocks.** It prints nothing and always exits 0. Each post may take 500 ms.
- **Starts the server.** When no server answers, it starts one in the background and retries for up to 5 seconds. It never does this for SessionEnd or Interrupt, which the agent waits for (`must_be_quick`), or when `AGBOARD_AUTOSTART=0` is set.

## Reporting from an ordinary chat {#report-from-chat}

The `return` Skill is how a chat the user opened outside the board saves its outcome on an existing card (see [Return work from an ordinary chat](../../guide/delegate/agents.md#return-from-chat)). Its `description` names the request in English and Japanese ("return this to #42", "この結果を #42 に戻して") and says that a card number mentioned in passing is not one; `/return` and `$return` call it by name. The entry is one line, `` !`agboard skills return` ``.

The topic keeps the report to one exchange: read the card with `show`, take the summary, the checked text, and the link from the chat, and run `result return --json`. The answer names the card and, from `reportOnly`, says why a requested final result stayed a report. Afterwards the chat is ordinary again. See [Return work done off the board](../../guide/reference/cli.md#return-a-result) for the command.

## Writing a current spec {#reverse-spec}

::: info Public preview
The reverse-spec feature (the `reverse-spec` Skill and the `agboard spec` commands) is in public preview: its procedure, commands, and output may change. Its help text and Skill say so; see [Feature stages](../../guide/feature-stages.md#reverse-spec) for what the user is told.
:::

The `reverse-spec` Skill is the entry of a chat the user opened to write the current spec of one feature (see [Write the current spec of a feature from its code](../../guide/delegate/agents.md#reverse-spec)). Its `description` names the request in English and Japanese ("write the current spec of PROJECT_DOCS", "PROJECT_DOCS の現行仕様を起こして"), and `/reverse-spec` and `$reverse-spec` call it by name. The entry is one line, `` !`agboard skills reverse-spec` ``.

The topic keeps the agent on the commit that `spec scope` resolved. It reads code only with `spec read`, which serves blobs of that commit and refuses what the scope's rules exclude, and it does not open repository files with other tools, which would read the working tree. It runs no test unless the user asks. The draft goes to the system's temporary folder with `source_commit` in its front matter, and `spec check` verifies every reference and tag against the same commit before the agent shows it (see [Check a reverse-spec draft](../../guide/reference/cli.md#spec-check)). The review stays in the chat.

Saving is the last step, and only on the user's word. `spec save` (`src/business/specs/save.rs`) is the one writer: it runs the same check, refuses a draft with problems or with a front matter that would drop the feature from the Feature Catalog, finds the destination as `spec scope` does, and compares the spec file with the `destination.revision` that `spec scope` reported (`sha256:` of the bytes). Under the project's write lock, it writes a hidden temporary file in the destination folder and moves it into place with a hard link (a new file) or a rename (a replacement). See [Save the reviewed current spec](../../guide/reference/cli.md#spec-save).

`spec diff` (`src/business/specs/diff/`) compares a saved spec with newer code (see [Compare a saved spec with the code now](../../guide/delegate/agents.md#compare-spec)). It lists the paths that differ between `source_commit` and the compared commit (`git diff --name-status -M`), and for each reference into a changed file reads the `-U0` hunks (`hunks.rs`) to map the line range: untouched lines are `moved` (or `same`), a range a hunk overlaps is `changed`, and a removed or excluded file, or a symbol that no longer occurs, is `removed` (`compare.rs`). The command writes no Docs file; `--write-draft` makes a new draft outside the Docs (`draft.rs`), which reaches the Docs only through `spec save`.

## Language of agent text {#language-of-agent-text}

The language saved in the settings decides the language of everything an agent writes onto the board: titles, bodies, acceptance conditions, epics, history reasons, and result titles and summaries. Chat replies follow the user's language. Two parts carry this:

- **The progress table.** `locale` is present whenever a language is saved and read on every call, so a change applies to the next write. The Skill topic `agboard skills language` says that `locale` overrides the conversation language, the task body's language, and the language of tool output.
- **A check at write time.** The CLI checks the new text of an AI write before anything is saved: `add` (including `--batch`), `edit`, `epic add` and `epic edit`, sends with a reason, `history add`, the reasons of `mv` and `state`, `result add` and `result return`, and `inventory`. Text in the other language fails with `content_language_mismatch` and changes nothing; the agent rewrites it and runs the command again. The web API, `--actor human`, and the product's own generated text are not checked.

The check is a heuristic in `src/content_language.rs` and works line by line. It first drops fenced code, inline code, URLs, file paths, quoted passages (`「…」`, `『…』`, straight and curly double quotes, and lines starting with `>`), and the YAML keys of the frontmatter. With `ja` saved, a line is refused when it has at least four Latin-letter words and no Japanese character, so product names and identifiers inside Japanese prose pass. With `en` saved, a line is refused when two or more Japanese characters remain. For a body or document edit, only lines that are not in the previous text are checked. Nothing is checked when no language is saved.

## Sample cards of the first-run guide

Cards that an earlier first-run guide created carry an `onboardingSample` identity. The progress table and the hook leave out every card with this identity, whatever its lane or run state, so an agent never picks one up. Create and edit requests have no field for it, and moves, history updates, archiving, and restoring keep it.

## The plugin

The Skills and the hooks are distributed as one plugin, `agboard`, from a marketplace in this repository. Both agents install it with their own plugin commands, so agboard embeds no copy of the hook and manifest files. The text of the Skills is the exception: the binary embeds it (see [The Skill from the binary](#the-skill-from-the-binary)), so the plugin's Skills are only entries that ask `agboard` for it.

| Path | Contents |
| --- | --- |
| `.agents/plugins/marketplace.json` | The Codex marketplace catalog, named `agboard`. |
| `.claude-plugin/marketplace.json` | The Claude Code marketplace catalog, named `agboard`. |
| `plugins/agboard/.codex-plugin/plugin.json`<br>`plugins/agboard/.claude-plugin/plugin.json` | The plugin manifests. |
| `plugins/agboard/skills/agboard/` | The entry of the `agboard` Skill: `SKILL.md` only. |
| `plugins/agboard/skills/remote/` | The `remote` Skill: `SKILL.md` only. |
| `plugins/agboard/skills/return/`<br>`plugins/agboard/skills/reverse-spec/` | The entries of the `return` and `reverse-spec` Skills: `SKILL.md` only, which runs `agboard skills return` or `agboard skills reverse-spec`. |
| `plugins/agboard/hooks/codex.json`<br>`plugins/agboard/hooks/claude.json` | The hooks of each agent: `agboard hook` and `agboard lamp hook`. |

The plugin versions in both manifests equal the crate version, and the hook commands carry no version. `tests/plugin_layout.rs` and `scripts/release/check-version.py` check this, so a release tag always holds a plugin of the same version as the binary.

## Hook skip and errors

The hook resolves the project with `FileStore::resolve_binding_among` (`src/business/store/bindings.rs`), which returns a `ResolvedBinding` (the project and the bound root). Ordinary commands go through `project_for_folder_among` and keep their `folder_unbound` error.

| Input or state | Behavior |
| --- | --- |
| The `cwd` is a bound root, a subfolder, or inside a nearer nested binding | The nearest project only, as `AGBOARD_PROGRESS`. |
| The bindings are valid, the `cwd` is readable, and no binding matches | Nothing on stdout or stderr, exit code 0. The board is not read. |
| The nearest binding names a project that is gone | `bound_project_missing`. It never falls back to a parent. |
| The bindings cannot be read | `AGBOARD_ERROR` with the cause. It is not treated as unbound. |
| The input cannot be read or is not valid JSON | `invalid_hook_input`. |
| The `cwd` is missing, `null`, or empty | The process working folder is used. |
| The `cwd` is not a string, or is a relative path | `invalid_hook_input`. |
| The `cwd` does not exist or cannot be read | `hook_cwd_unavailable`. It is never turned into a skip. |
| An explicit `--project` | The named project wins. A name that is not found is `project_not_found`. |
| The table is over 256 KiB | `context_too_large`. |

The hook never uses the network or writes settings. Its side effects are starting the server and, at session start, starting the [automatic plugin update](#automatic-plugin-update) in the background when the plugin differs. The only notice it adds is the one that update gives. Older plugins still run the hook with `--plugin-version <version>`; the option is accepted and ignored.

## The Skill from the binary

The `agboard` Skill text is embedded in `agboard` at build time, so it always matches the binary that runs it. `agboard skills` prints the main text (`src/skills/main.md`, without frontmatter). `agboard skills <topic>` prints one reference or template from `src/skills/topics/`: `project`, `language`, `files`, `work-loop`, `file-format`, `planning`, `fixed-epic-bodies`, `drafts`, `phone`, `results`, `return`, `reverse-spec`, `release-report`, `task-template`, `epic-template`, `bug-epic-template`, or `enhancement-epic-template`. A name that is no topic prints the list of topics.

The main text holds only the rules an agent follows every time, and each of its sections points to the topic with the procedure, command usage, and examples. Claude Code inlines a `!` command's output only up to about 30,000 characters, so a unit test keeps the main text and every topic at 28,000 characters or fewer; move situational sections into topics when it grows. The command reads and writes nothing, takes no lock, starts no server, uses no network, and always exits 0, even when no data area can be resolved.

The plugin's `SKILL.md` keeps `name`, `description`, and `compatibility`, adds `allowed-tools: Bash(agboard *)`, and has one body line, `` !`agboard skills` ``. Claude Code replaces that line with the command's output when the Skill is invoked, and the `allowed-tools` rule lets the command and the agent's later `agboard` commands run without a prompt. Agents without command injection (Codex) read the sentence after it and run `agboard skills` themselves. The `remote` Skill stays static in the plugin. The repository's `.claude/skills/agboard` and `.claude/skills/remote` are symbolic links to the plugin's Skill folders, so this repository's own Claude Code sessions use the same entries and the `agboard` on `PATH`.

## Automatic plugin update

Both agents keep the plugin as a copy of the marketplace at an installed tag, so a new `agboard` leaves the old plugin in place. The build script (`build.rs`) hashes every file under `plugins/agboard/` (a `.DS_Store` excluded) and embeds the file list and the hash (`src/plugin_hash.rs`, `src/setup/auto_update.rs`). The hash is FNV-1a over each relative path and file content. The plugin manifests hold the crate version, so every release changes the hash.

At SessionStart, after the progress table, the hook finds the installed plugin from the root variable the agent sets (`CLAUDE_PLUGIN_ROOT` for Claude Code, `PLUGIN_ROOT` for Codex with `CLAUDE_PLUGIN_ROOT` as a fallback), hashes the same relative files there (files the agent added are ignored; a missing file is a difference), and compares. A match, a missing or empty root variable, another hook event, or `AGBOARD_NO_PLUGIN_AUTO_UPDATE` set to anything but `0` does nothing. On a difference it starts `agboard update --agent <agent> --yes --background` as a detached process with no input or output, so the hook returns within its time limit, and adds an `AGBOARD_NOTICE`: the plugin is being updated to the version of `agboard` and applies from the next session. The notice is also the whole output when the folder is unbound.

The background run does what `agboard update` does for that agent, with these differences:

- **Lock.** It takes `<data>/plugin-update/<agent>.lock` (created exclusively; a lock older than 15 minutes is stale and replaced). Concurrent sessions see a live lock and do nothing, so the plugin is reinstalled once.
- **Record.** It writes `<data>/plugin-update/<agent>.json` (`hash`, `ok`, `at`, `version`) first with `ok: false` and again when it ends. For the same hash, a failed or unfinished attempt is not repeated for 6 hours, and the hook says instead that the automatic update did not complete and the user should run `agboard update`; a finished attempt that still leaves a different plugin (a build from a checkout) is not repeated for 24 hours and says nothing.
- **Trust.** Codex keys trust on the hook definition. After the reinstall, the background run asks `plugin list --json` for the folder Codex installed the plugin into and trusts the Agent Board hooks, the way `agboard update --yes` does (`trust.rs`), only when the installed `hooks/codex.json` is byte-identical to the definition embedded in this binary. An unknown install folder, a definition that differs, or a failure to trust trusts nothing and records the attempt as failed; the user then runs `agboard update`. The notice says this only when the definition changed.
- **Installed copies only.** The hook acts only when the plugin root lies inside a `plugins/cache` folder, which is where the agents keep marketplace installs; a checkout or `--plugin-dir` copy is left alone.
- **Tag check.** With the default source, before any agent command, it runs `git ls-remote --exit-code --tags <repo> refs/tags/v<version>` (15 second limit) and goes on only when that exits 0. An absent tag, a network error, a timeout, or no `git` stops it and records a failed attempt, so it never removes a marketplace it cannot add again.
- **Silence.** It prints nothing and the hook never waits for it.

`AGBOARD_PLUGIN_MARKETPLACE` replaces the source, as for `agboard update`; tests use it with the fake agent commands of `tests/support/fake_agents.rs`. For what users see, see [Update the plugin](../../guide/delegate/agents.md#update-the-plugin).

## Setup and update

`agboard setup` and `agboard update` share `src/setup/`, and `src/cli/commands/setup.rs` handles both. They need no project and resolve the data area once through the shared path resolution. `agboard setup remote` sets up the phone access through Tailscale and is described in [Remote access](./remote-access.md). For what users see, see [Set up your agents](../../guide/delegate/agents.md#set-up-your-agents) and [Setup and update](../../guide/reference/cli.md#setup-and-update).

A run has two phases:

1. **Prepare (read-only).** `prepare.rs` finds each agent's command on `PATH`, reads the installed plugin with `plugin list --json` (its version and, when the listing names its folder, whether its files hash like the shipped plugin), and, for `setup`, reads and plans the settings files. An agent whose command is missing is skipped with the reason, and `update` skips an agent that has no plugin. A settings file that cannot be used stops the whole run before anything is written. A dry run stops after this phase, so it uses the same checks. `setup` plans an install when the plugin is missing or differs from the shipped one; `update` always reinstalls.
2. **Execute.** After the user agrees, `execute.rs` creates the shared folder and writes the settings files, all or none. It then runs each agent's plugin commands and, for Codex, trusts the hooks. A failure in this step stops only that agent; the files already written stay, because they are correct on their own and the command can be run again.

The pieces:

- **Agent commands.** `agent_cli.rs` finds `codex` and `claude` on `PATH` without a shell, runs them with no input and a time limit, and captures their output. Tests put fake commands first on `PATH` (`tests/support/fake_agents.rs`), so no test reaches a real agent or the network.
- **Plugin install.** `plugin.rs` adds the marketplace at the tag `v<version>` of `https://github.com/FooQoo/agent-board.git`, then runs `codex plugin add agboard@agboard`, or `claude plugin install` and `claude plugin update`. When the marketplace was already added from another source, it removes the marketplace and adds it again; this is how both agents move a marketplace to a new tag. `AGBOARD_PLUGIN_MARKETPLACE` replaces the source with another location, such as a local checkout, for development.
- **Settings files.** `plan.rs`, `codex.rs`, and `claude.rs` compute the new bytes of each file. Codex TOML is edited with `toml_edit`, preserving comments, other keys, and arrays; Claude Code JSON keeps unknown keys. Codex gets the data folder in `sandbox_workspace_write.writable_roots` and the rules file `$CODEX_HOME/rules/agboard.rules`; Claude Code gets it in `permissions.additionalDirectories`. `update` changes no settings file.
- **Writing.** `apply.rs` and `apply/files.rs` back up each existing file to `<file>.agboard-backup…` in the same folder, replace it through a temporary file and a rename, and undo what this run wrote when a later write fails. A file that changed after planning is never overwritten. Symbolic links are resolved and the real file is edited.
- **Hook trust.** `trust.rs` starts `codex app-server`, lists the hooks with `hooks/list`, and stores the current hash of each Agent Board hook under `hooks.state` with `config/value/write`. Only the plugin's own hooks are touched. Codex ties trust to the plugin's content, so every install or update trusts the hooks again.
- **Report.** `report.rs` gives each agent `updated`, `unchanged`, `planned`, `skipped`, or `failed`, as text or JSON. The exit code is 1 when an agent failed, or when `setup` could set up no agent.

Setup never switches permission modes or managed settings. What it may and may not grant is part of the [Security model](./security.md#agent-access-setup).
