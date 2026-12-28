# Agent integration

Coding agents such as Claude Code and Codex use Agent Board through the Agent Board plugin: Skills that tell them how to work with the board, and hooks that run on the agent's own events. The board never starts, stops, or supervises an agent. An agent reads its tasks with the `agboard` command and reports on them itself, and it asks the user anything it needs in its own chat.

This page explains each piece, the launcher that runs the binary, and what `agboard setup` changes. The user-facing workflow is in [Working with agents](../../guide/delegate/agents.md), and the JSON an agent receives is in [Hook and progress output](../reference/agent-output.md).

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
| Skill `board` | `plugins/agboard/skills/board/SKILL.md` | Opens the board (`open`), stops the server (`stop`), hands over to `remote` (`phone`), or runs `agboard setup` with a dry run first and `--yes` after the user agrees (`access`). |
| Launcher | `plugins/agboard/scripts/` | Downloads and runs the binary of the newest release (see [The launcher](#the-launcher)). |
| Skill `return` | `src/skills/topics/return.md`, printed by `agboard skills return` | Saves the outcome of an ordinary chat on an existing card as one result with `result return`, then goes back to the chat. |
| Skill `reverse-spec` | `src/skills/topics/reverse-spec.md`, printed by `agboard skills reverse-spec` | Writes the current spec of one feature from its code and tests at one commit (public preview). |
| Progress hook | `agboard hook` (`src/agent/hook.rs`) | Adds the current progress table to the agent's context at session start and after tool calls. |
| Progress table | `src/business/progress.rs` | The list of workable tasks, shared by `agboard progress` and the hook. |
| Inventory reminder | `src/agent/inventory.rs` | About every 30 minutes, asks the agent to take stock of the tasks in Doing with one `agboard inventory` call. |
| Lamp hook | `agboard lamp hook` (`src/agent/lamp/`) | Sends the state of each chat to the [Lamp](./server-and-ui.md#lamp). Prints nothing. |

A typical loop: the hook shows the progress table, the agent reads only the `EPIC.md` and `TASK.md` it needs, clarifies an unclear title with `agboard edit --title` while keeping the original request, moves the task to Doing, records a decision that matters later, checks the acceptance conditions off, and records the final result, after which automatic Done finishes the task. When the agent needs the user, it asks in its chat; the CLI help says so in its rules ("The board takes no questions: ask the user in your chat."). Title refinement is a Skill instruction, not a server feature.

History keeps decisions and their grounds. A lane move carries its decision in the `--reason` of `mv`; a decision that changes no lane but matters later is added once with `history add`. Reading the list and `result add` add nothing. The body keeps the plan and concise verification results, and images can be attached when visual proof helps.

A request for many tasks becomes a plan. For a request for the plan only, the Skill creates the epic and its tasks in the Backlog; a whole plan can be created in one call with `agboard add --batch` (see [Planned tasks and inventory](../../guide/delegate/inventory.md)). Backlog tasks reach Todo only by a send: a person sends them, or the agent does when the user told it to. For a request to carry out the work, the Skill creates ordinary Todo tasks and works in the epic's order. Apart from the Backlog fence and `human_only` on an agent's forced send, the CLI does not enforce these Skill rules.

The Skill gives `BUG` and `ENHANCEMENT` a fixed body: they are ongoing classification epics, not per-feature plans. Their bodies are the topics `bug-epic-template` and `enhancement-epic-template` of `agboard skills`. After a one-time initialization in the board's language, plans and outcomes go on tasks only. This is a Skill rule, not a server-side restriction.

## The progress table and the hook {#progress-table-and-hook}

The progress table lists Todo and Doing tasks, grouped by epic in `waves` order, with each task's ID, title, owner, lane, acceptance counts, and the paths of its `EPIC.md` and `TASK.md`. It never includes bodies or history.

`nextTasks` (`next_tasks` in `src/business/progress/next.rs`) names up to three AI tasks to pick up now:

1. Startable Doing tasks (`resume`).
2. Startable Todo tasks (`next_in_epic`).

A Todo task is held back while a task of an earlier wave of its epic is not Done (archived tasks are ignored), except in the open-ended `BUG` and `ENHANCEMENT` epics, whose cards keep no order. Other dependencies are prose in `EPIC.md` and are not evaluated. Backlog tasks, drafts, and archived tasks are never listed in `nextTasks`. `--include-done <COUNT>` adds the most recently completed tasks (`Include` in `src/business/progress/types.rs`); the default adds nothing.

The hook identifies the project from the nearest bound ancestor of the input `cwd` (or the process folder), never from a session ID. It never selects every project when the folder is unbound, and never falls back to a parent when the nearest binding is broken. The table carries the board's saved language as `locale` whenever one is saved (see [Language of agent text](#language-of-agent-text)). The hook returns the table as `AGBOARD_PROGRESS` JSON in `hookSpecificOutput.additionalContext`, or an `AGBOARD_ERROR` such as `bound_project_missing`.

### Where it is registered

The plugin registers `agboard hook --agent <agent>` without a project name, through the launcher; see [Hook registration](#hook-registration) for every hook.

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
| `area` | What the rule is about: `Record`, `Acceptance`, `Flow` (how cards move between the lanes and which task comes next), or `Epic`. |
| `kind` | `Definite` for a violation the rule verified, `Check` for a trigger the agent judges. |
| `check` | A function over `Facts` (the progress table, the clock, and the language) that returns zero or more `Finding`s: a text and, when it applies, a `task_id` or `epic_id`. |

The text of every reminder follows the `locale` of the progress table: with `"ja"` the sentences are Japanese, otherwise English. A rule picks its sentence with `Facts::lang`, so a new rule gives both languages. The `rule` and `kind` values, commands, IDs, and JSON keys stay as they are. The error text of a hook failure (`AGBOARD_ERROR`) stays English.

The rules:

- **`final-result`** (Record, Definite). A task listed in `finalResultMissing` (all conditions met, no final result) gives a reminder asking for `result add <id> --final`.
- **`conditions`** (Acceptance, Check). An AI task in Doing has a recorded final result but fewer conditions done than it has: record the verification and set the conditions done in `TASK.md`.
- **`epic-close`** (Epic, Definite). An entry of `epicsToClose` (an epic other than `BUG` and `ENHANCEMENT` whose tasks are all Done and whose `EPIC.md` body still has an unchecked `- [ ]`): verify the reference conditions and record the outcome.
- **`lane-review`** (Flow, Check). No card has changed lane for 30 minutes (`LANE_REVIEW_MINUTES` in `src/business/progress/nudge/state_rules.rs`), and Doing holds a card or Todo holds an AI card. One reminder lists the cards and says what to do with each group: for Doing, "Doing holds cards with nothing recorded since the last move: …", resume the ones that can continue, ask the person about a card waiting its turn, and confirm the completion of a card whose conditions are met. A card whose latest history entry is later than the last lane move counts as reviewed and is left out until the next lane move. Drafts and Backlog cards never count.
- **`next-task`** (Flow, Check). `nextTasks` has an entry and no AI task that is not a draft is in Doing: pick up the first one (read its epic and `TASK.md`, then `mv <id> doing --actor ai`).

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
- **A check at write time.** The CLI checks the new text of an AI write before anything is saved: `add` (including `--batch`), `edit`, `epic add` and `epic edit`, sends with a reason, `history add`, the reasons of `mv`, `result add` and `result return`, and `inventory`. Text in the other language fails with `content_language_mismatch` and changes nothing; the agent rewrites it and runs the command again. The web API, `--actor human`, and the product's own generated text are not checked.

The check is a heuristic in `src/content_language.rs` and works line by line. It first drops fenced code, inline code, URLs, file paths, quoted passages (`「…」`, `『…』`, straight and curly double quotes, and lines starting with `>`), and the YAML keys of the frontmatter. With `ja` saved, a line is refused when it has at least four Latin-letter words and no Japanese character, so product names and identifiers inside Japanese prose pass. With `en` saved, a line is refused when two or more Japanese characters remain. For a body or document edit, only lines that are not in the previous text are checked. Nothing is checked when no language is saved.

## Sample cards of the first-run guide

Cards that an earlier first-run guide created carry an `onboardingSample` identity. The progress table and the hook leave out every card with this identity, whatever its lane, so an agent never picks one up. Create and edit requests have no field for it, and moves, history updates, archiving, and restoring keep it.

## The plugin

Agent Board is distributed only as one plugin, `agboard`, from a marketplace in this repository. Both agents install it with their own plugin commands, so agboard embeds no copy of the hook and manifest files. The plugin holds no binary either: its launcher downloads the binary of the newest release (see [The launcher](#the-launcher)). The text of the Skills is embedded in the binary (see [The Skill from the binary](#the-skill-from-the-binary)), so most of the plugin's Skills are only entries that ask `agboard` for it.

| Path | Contents |
| --- | --- |
| `.agents/plugins/marketplace.json` | The Codex marketplace catalog, named `agboard`. |
| `.claude-plugin/marketplace.json` | The Claude Code marketplace catalog, named `agboard`. |
| `plugins/agboard/.codex-plugin/plugin.json`<br>`plugins/agboard/.claude-plugin/plugin.json` | The plugin manifests. |
| `plugins/agboard/skills/agboard/` | The entry of the `agboard` Skill: `SKILL.md` only. |
| `plugins/agboard/skills/remote/` | The `remote` Skill: `SKILL.md` only. |
| `plugins/agboard/skills/board/` | The `board` Skill: `SKILL.md` only. |
| `plugins/agboard/scripts/` | The launcher: `agboard` and `lib.sh` for `sh`, `agboard.ps1` for PowerShell, and the `session-start` hook. |
| `plugins/agboard/skills/return/`<br>`plugins/agboard/skills/reverse-spec/` | The entries of the `return` and `reverse-spec` Skills: `SKILL.md` only, which runs `agboard skills return` or `agboard skills reverse-spec`. |
| `plugins/agboard/hooks/codex.json`<br>`plugins/agboard/hooks/claude.json` | The hooks of each agent: `session-start`, `agboard hook`, and `agboard lamp hook`, all through the launcher. |

The plugin has a version of its own, written in the plugin templates under `scripts/brand/templates/` and the same in both manifests and the Claude Code catalog. It is not the crate version, and a release does not change any plugin file: Codex asks users to trust a plugin's hooks again when the plugin changes, and its hooks stay silent until then. A change to the plugin raises its version, so that Claude Code offers the update. `tests/plugin_layout.rs` pins the version together with a hash of the plugin's files, so a change cannot slip in by accident, and `scripts/release/check-version.py` checks that the hook commands are the fixed launcher commands.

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

The hook never uses the network or writes settings. Its only side effect is starting the server. Older plugins still run the hook with `--plugin-version <version>`; the option is accepted and ignored.

## The Skill from the binary

The `agboard` Skill text is embedded in `agboard` at build time, so it always matches the binary that runs it. `agboard skills` prints the main text (`src/skills/main.md`, without frontmatter). `agboard skills <topic>` prints one reference or template from `src/skills/topics/`: `project`, `language`, `files`, `work-loop`, `file-format`, `planning`, `fixed-epic-bodies`, `drafts`, `phone`, `results`, `return`, `reverse-spec`, `release-report`, `task-template`, `epic-template`, `bug-epic-template`, or `enhancement-epic-template`. A name that is no topic prints the list of topics.

The main text holds only the rules an agent follows every time, and each of its sections points to the topic with the procedure, command usage, and examples. Claude Code inlines a `!` command's output only up to about 30,000 characters, so a unit test keeps the main text and every topic at 28,000 characters or fewer; move situational sections into topics when it grows. The command reads and writes nothing, takes no lock, starts no server, uses no network, and always exits 0, even when no data area can be resolved.

The plugin's `SKILL.md` keeps `name`, `description`, and `compatibility`, adds `allowed-tools: Bash(sh *agboard*), PowerShell(powershell *agboard.ps1*)`, and runs `` !`sh "${CLAUDE_PLUGIN_ROOT}/scripts/agboard" skills` ``. Claude Code replaces that line with the command's output when the Skill is invoked, and the `allowed-tools` rule lets the command and the agent's later launcher commands run without a prompt. Agents without command injection (Codex) read the lines after it and run the launcher themselves; when `${CLAUDE_PLUGIN_ROOT}` is not replaced, the entry tells the agent to use the absolute path of the plugin folder. The `remote` and `board` Skills stay static in the plugin. The repository's `.claude/skills/agboard` and `.claude/skills/remote` are symbolic links to the plugin's Skill folders, so this repository's own Claude Code sessions use the same entries.

## The launcher {#the-launcher}

The plugin is the only way Agent Board is distributed. It does not contain the binary, and it names no version of it: `plugins/agboard/scripts/agboard` (POSIX `sh`, with `lib.sh`) and `plugins/agboard/scripts/agboard.ps1` (PowerShell, for Windows without `sh`) run the binary of the newest published release.

To download, the launcher reads `SHA256SUMS` from `https://github.com/FooQoo/agent-board/releases/latest/download/`, which always serves the newest published Release (never a draft). The archive names in it carry the version, so the line for this computer's target gives both the version and the checksum. When the binary of that version is not installed yet, the launcher downloads `agboard-<version>-<target>.tar.gz` (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`) or `agboard-<version>-x86_64-pc-windows-msvc.zip` from the Release `v<version>`, checks it against that checksum, unpacks it into a temporary folder, and moves it to `${XDG_DATA_HOME:-~/.local/share}/agboard/bin/<version>/` or `%LOCALAPPDATA%\agboard\bin\<version>\`. Only then does it write the version to the file `version` beside `bin/`, which names the binary every later run uses; the file's modification time is when the launcher last looked. Windows on ARM uses the x86_64 build; Linux on ARM64 is not supported. The programs folder is outside the data area on purpose: a sandboxed agent may write the data area, while hooks run outside the sandbox, so a binary there could be replaced by the agent.

- **Updates.** The `session-start` hook looks for a newer release when `version` is more than a day old, and moves to it only after its checksum matched. No other hook or command uses the network once a binary is installed, so they stay fast, and a release reaches every user within a day without a plugin update.
- **Failures.** A failed step writes one line to `fetch.log` in the programs folder and leaves no partial binary; the installed version keeps running. A successful download or check removes the log and deletes other versions older than 14 days (a running board may still use one).
- **Hooks never wait or fail.** For `hook` and `lamp hook`, a missing binary means exit 0 with no output. Only the `session-start` script downloads from a hook, and only when `fetch.log` is older than 30 minutes or absent. A command run by the agent or the user downloads at once when no binary is installed and, on failure, prints `agboard could not be set up: <reason>` and exits 1.
- **A stable path.** The plugin's folder changes with every plugin update, so the `session-start` script writes a small `sh` script, `agboard` at the top of the programs folder, that runs the launcher of the plugin that wrote it. It rewrites the script only when it names another launcher.
- **`AGBOARD_LAUNCHER`.** The launcher sets it to the stable path when that script exists, else to its own path. With it set, `agboard skills` starts every text with a note that tells the agent to run each `agboard` command as `sh "<path>" …`, because `agboard` is not on `PATH`.
- **No approval prompts in Codex.** Codex asks before it runs a command outside its sandbox unless a rule of its own allows it. A plugin cannot ship such a rule, so the `session-start` script of a Codex session writes `${CODEX_HOME:-~/.codex}/rules/agboard.rules` with one `prefix_rule` that allows `sh` followed by the stable path or by the plugin's launcher: the two command forms that the Skills and `agboard skills` tell the agent to use. The file starts with a line that marks it as written by the plugin, and the script replaces only such a file, or the one an earlier `agboard setup` wrote; a file without that line is the user's and is left alone. Codex reads its rules when a session starts, so the rule takes effect from the session after the one that wrote it, and a plugin update changes the launcher's path in it at the next session start. The PowerShell launcher writes neither the stable path nor the rule.
- **Development.** `AGBOARD_BIN` runs another binary, such as `target/debug/agboard`, instead of the downloaded one, and the launcher then never looks for a release. `AGBOARD_RELEASE_URL` replaces the download location (also `file://`) for both `SHA256SUMS` and the archive; the checksum must still match.

`tests/plugin_launcher.rs` runs the launcher against a local release folder, including the move to a newer release a day later, and the Windows CI job runs `scripts/ci/launcher-smoke.mjs` with the PowerShell launcher.

### Hook registration {#hook-registration}

Every hook command goes through the launcher. Claude Code has one `command` per hook, written as a polyglot that runs `scripts/agboard.ps1` in PowerShell and `scripts/agboard` in `sh`; Codex has `command` for `sh` and `commandWindows` for PowerShell.

| Agent | Events | File |
| --- | --- | --- |
| Claude Code | SessionStart: `session-start claude` (async, 180 seconds) and `agboard hook --agent claude` (`startup`, `resume`, `clear`, `compact`); PostToolUse, PostToolUseFailure: `agboard hook --agent claude` | `plugins/agboard/hooks/claude.json` |
| Codex | SessionStart: `session-start codex` (async, 180 seconds) and `agboard hook --agent codex` (`startup`, `resume`, `clear`, `compact`); PostToolUse: `agboard hook --agent codex` | `plugins/agboard/hooks/codex.json` |

`session-start` downloads the binary when it is missing and then runs `agboard lamp hook` with the same input, which starts the server. Any other event name in the input makes the progress hook print nothing. Codex runs a plugin's hooks only once the user trusts them with `/hooks`; the trust is tied to the hook content, so Codex asks again after every plugin update.

## Setup {#setup}

`agboard setup` lives in `src/setup/`, and `src/cli/commands/setup.rs` handles its command line. It installs, updates, and trusts nothing: the plugin is installed with each agent's own plugin command. Setup only prepares the data area and gives the agents access to the shared folder through their user settings. It needs no project, resolves the data area once through the shared path resolution, and does not look for the agents on `PATH`. The `board` Skill runs it for `/agboard:board access`. `agboard setup remote` sets up the phone access through Tailscale and is described in [Remote access](./remote-access.md). For what users see, see [Let the agents edit the shared files](../../guide/delegate/agents.md#let-agents-edit) and [Setup](../../guide/reference/cli.md#setup).

A run has two phases:

1. **Prepare (read-only).** `prepare.rs` reads and plans the settings files of the chosen agents. A settings file that cannot be used stops the whole run before anything is written. A dry run stops after this phase, so it uses the same checks.
2. **Execute.** After the user agrees, `execute.rs` creates the shared folder and writes the settings files, all or none.

The pieces:

- **Settings files.** `plan.rs`, `codex.rs`, and `claude.rs` compute the new bytes of each file. Codex TOML is edited with `toml_edit`, preserving comments, other keys, and arrays; Claude Code JSON keeps unknown keys. Codex gets the data folder in `sandbox_workspace_write.writable_roots` when `sandbox_mode` is `workspace-write` and no permission profile is set, otherwise a manual step; nothing with `danger-full-access`. Claude Code gets it in `permissions.additionalDirectories`.
- **Writing.** `apply.rs` and `apply/files.rs` back up each existing file to `<file>.agboard-backup…` in the same folder, replace it through a temporary file and a rename, and undo what this run wrote when a later write fails. A file that changed after planning is never overwritten. Symbolic links are resolved and the real file is edited.
- **Report.** `report.rs` gives each agent `updated`, `unchanged`, or `planned`, with its files, `fullAccess`, and `manualSteps`, as text or JSON. The exit code is 0 on success, 2 for a bad command line, and 1 for another error such as a settings file that cannot be read.

Setup never switches permission modes or managed settings. What it may and may not grant is part of the [Security model](./security.md#agent-access-setup).
