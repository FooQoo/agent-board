# The fake agent CLIs

The end-to-end specs and the capture scripts never start a real `claude`, a real `codex`, or a real external provider. They put three fake commands first on the `PATH` of the `agboard serve` they start, and each fake plays a script: a small JSON file that says what the agent says and does, step by step. With the fakes, planning, execution, questions, registering results, stopping, and resuming all run end to end, with no account, no network, and no real CLI on the machine.

This page explains how to use the fakes in a spec or a capture script and how to write a script. For what the board does with an agent's output, see [Agent integration](./agents.md#acp-path).

## What is there

```mermaid
flowchart LR
    Spec["Spec or capture script"] -->|"installFakeAgents"| Bin["bin/<br/>claude, codex, fake-provider"]
    Spec -->|"useScript"| State["fake-state/<br/>script, signals, marks"]
    Serve["agboard serve<br/>PATH = bin first"] -->|"agboard acp claude / codex"| Bin
    Bin -->|"plays"| Script["e2e/fixtures/runs/*.json"]
    Script -->|"run steps"| Board["agboard commands<br/>on the same board"]
```

| Fake | Started as | Speaks | Source |
| --- | --- | --- | --- |
| `claude` | `claude -p --input-format stream-json --output-format stream-json …`, by the board's own Claude agent (the hidden `acp claude` subcommand) | The JSON lines of Claude Code, in the shapes `src/system/providers/acp_agent/claude/items.rs` reads | `e2e/helpers/agents/fake-claude.mjs` |
| `codex` | `codex … app-server --listen stdio://`, by the board's own Codex agent (the hidden `acp codex` subcommand) | The JSON-RPC of the Codex app-server | `e2e/helpers/agents/fake-codex.mjs` |
| `fake-provider` | The command of a provider registered with `agboard provider add -- <command>` | ACP over stdio, with `session/resume` and the steering extension | `e2e/helpers/agents/fake-provider.mjs` |

`claude` and `codex` also answer the plugin commands that `agboard setup` runs (`plugin list`, `plugin marketplace add`, `plugin add`, and, for `codex`, `app-server`'s `hooks/list` and `config/value/write`). They keep what is "installed" in files of the state folder, so the setup specs run on the same two commands (`plugin.mjs`). Any other arguments fail with `fake: unexpected arguments`, as an unexpected command should.

The Rust tests have their own fakes in `tests/support/fake_agents.rs` and `tests/fixtures/`. Both sets speak the same protocols, but the Rust ones are driven from Rust tests and the ones on this page from Playwright specs and capture scripts.

## Use the fakes in a spec

Every worker's main serve already has the fakes: `helpers/fixtures.ts` installs them in a folder of their own and starts the serve with that folder first on its `PATH`. A test that uses the main serve takes the `fakeAgents` fixture to choose a script and to read what the fake did. The fixture resets the state before each test, so no test sees the script, signals, or logs of another.

A spec that starts its own serve (a `beforeAll` with `startServe(home)`) installs the fakes itself:

```ts
import { installFakeAgents, type FakeAgents } from '../helpers/agents/install.mjs';

let fakeDir: string;
let fake: FakeAgents;

test.beforeAll(async () => {
  fakeDir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-fake-'));
  fake = installFakeAgents(fakeDir, { binary: cliBinary() });
  // …create the project; give its agent the tool `claude-code` (or `codex`, or `external:<id>`)…
  serve = await startServe(home, 0, { env: fake.env });
});

test.afterAll(async () => {
  await stopServe(serve);
  rmSync(fakeDir, { recursive: true, force: true });
});
```

Never change `process.env.PATH` of the test process: `fake.env` holds the `PATH` for the child that needs the fakes, and `startServe` takes it in its `env` option.

The run log specs need a project whose agent has a tool, which the main serve's board does not have. They take `test` from `helpers/agent-run.ts` instead: each worker starts one serve with the fakes and two projects, a test adds the cards it needs with their own titles, and the `runBoard` fixture resets the fake before each test.

The handle (`FakeAgents`, `helpers/agents/install.d.mts`) has these members:

| Member | What it does |
| --- | --- |
| `bin`, `state` | The folder with the commands and the state folder. |
| `env` | `{ PATH }` with `bin` first, to merge into the environment of the child that starts the agents. |
| `providerCommand` | The command to register as an external provider: `agboard provider add -- <providerCommand>`. Its tool is then `external:fake-provider`. |
| `useScript(name, agent?)` | Chooses the script the next launches play: a file name in `e2e/fixtures/runs/` without `.json`, or an absolute path. With `agent` (`claude`, `codex`, or `provider`) it applies to that fake only. A launch with no choice plays `default`. |
| `signal(name)` | Lets a script that waits on `{"wait": {"file": name}}` go on. |
| `pid(name)` | The process id a `{"spawn": name}` step recorded (`<name>-child` or `<name>-orphan`), or `undefined` before it ran. |
| `hasMark(name)` | Whether a script has reached `{"mark": name}`. |
| `output(name)` | What a step saved with `"save": name`: `{code, stdout, stderr}`, or `undefined` before it ran. |
| `launches(agent?)` | What the fakes were started with, oldest first: `{agent, args, cwd, resumed, session}`. |
| `messages(agent?)` | The first prompt and the notes the scripts took, oldest first: `{agent, text}`. |
| `pluginLog(agent)` | The plugin commands a fake `claude` or `codex` was given. |
| `reset()` | Forgets the script choice, signals, marks, outputs, and logs. |

Wait for what the fake does the way the rest of the suite waits: on the screen (`expect(...).toBeVisible()`), on an API response, or on a file. Use `{"mark": …}` with `expect.poll(() => fake.hasMark(name))` when no screen shows the point. A spec never needs a fixed wait, and neither does a script (see [How a script waits](#how-a-script-waits)).

## The fakes on Windows

The board starts `claude`, `codex`, and a provider as programs, and Windows finds only `.exe` files that way, so the installer cannot write a `.cmd` wrapper there. On Windows `installFakeAgents` compiles `e2e/helpers/agents/shim.rs` once with `rustc`, copies the result to `claude.exe`, `codex.exe`, and `fake-provider.exe`, and writes the node program, the script, and the environment of each next to it (`<name>.shim`). The `agboard` of the tools folder is a copy when a symlink cannot be made. The `run`, `question`, and `result` steps run `sh -c`, so a script that uses them needs `sh` on `PATH` (Git for Windows has one); `scripts/ci/run-smoke.mjs` uses only steps that need none.

## Use the fakes in a capture script

The capture scripts are Node files, so they use the same installer. `e2e/scripts/lib/sample-board.mjs` wraps it:

```js
import { binary, fakeAgents } from './lib/sample-board.mjs';

const fake = fakeAgents(tmp);   // installs in <tmp>/agent-bin and chooses the script `quiet`
spawn(binary, ['serve', '--port', String(port)], { env: { ...process.env, ...fake.env } });
```

The `quiet` script starts a session and ends its turn without doing anything, which is what `demo-video.mjs` needs: it puts the plan on the board itself, and the session only has to start and end cleanly on a machine with no agent. Pass another script name, as in `fakeAgents(tmp, 'default')`, to let the fake do the work.

## How a script is chosen

The fake reads the name of its script when it starts, from these places, first match wins:

1. `script.<agent>` in the state folder (`useScript(name, agent)`).
2. `script` in the state folder (`useScript(name)`).
3. The environment variable `AGBOARD_FAKE_SCRIPT`.
4. `default`.

A name is looked up in `e2e/fixtures/runs/` as given, then with `.json`, then with `.jsonl`. An absolute path is used as it is. A name that matches no file ends the fake with exit code 70 and the reason on stderr, which the board shows in the run log.

## Write a script

A script is a JSON file in `e2e/fixtures/runs/`. The simplest script is a list of steps, in a `.json` file (a JSON array) or a `.jsonl` file (one step per line):

```json
[
  { "say": "Looking at the card." },
  { "tool": "Read", "input": { "file_path": "README.md" }, "output": "ok" },
  { "say": "Done." }
]
```

A script that must act differently for different launches lists sessions. The first session whose `when` matches the launch is played:

```json
{
  "description": "What the script is for.",
  "sessions": [
    { "when": { "prompt": "Plan the request" }, "steps": [ … ] },
    { "when": { "resumed": true }, "steps": [ … ] },
    { "steps": [ … ] }
  ]
}
```

| `when` key | Matches |
| --- | --- |
| `prompt` | A regular expression, tested against the first message of the launch (`.` also matches a line break). A planning session's first message starts with `# Plan the request <id>`; one that asks to go on to implementation also contains `decide the size of the work`. |
| `resumed` | `true` when the launch resumes a saved session (`--resume`, `thread/resume`, `session/resume`), `false` otherwise. |
| `launch` | The number of the launch of this fake, from 1. |

A session with no `when` matches every launch, so put it last. A launch that matches no session ends the fake with exit code 70.

### Steps

Each step is an object with one of these keys. Strings in a step can use [variables](#variables).

| Step | What the fake does |
| --- | --- |
| `{"say": text}` | An assistant message. |
| `{"tool": name, "input": {…}, "output": text, "error": false}` | A tool call and its result, in order. Nothing is run. |
| `{"run": command, "as": var, "save": name}` | A `Bash` tool call that really runs `command` with `sh -c` and shows its output as the result (an exit code other than 0 is an error result). `agboard` in the command is the binary the installer was given, and the command has the session's own environment, so it acts on the board as the real agent's command does (with its connection when the board started the session). `"as"` parses the output as JSON into a variable; `"save"` keeps `{code, stdout, stderr}` for `fake.output(name)`. |
| `{"question": {…questions-json…}, "wait": true}` | The `agboard message ask` command of the session, with the questions as `--questions-json`. With `wait` (the default) the tool call stays running until a person answers, as a real question does; the result is the command's output. `"wait": false` asks with `--no-wait`. `"task"` names the card (default: the card the prompt names, if any). |
| `{"result": {"summary": text, "final": true, "plan": "RP-1", "task": id}}` | `agboard result add` for the card of the prompt: the final result by default, or a planned result with `plan`. |
| `{"permission": {"tool": "Bash", "input": {…}}}` | A tool call that asks the board for permission and waits for the decision. It sets the variable `decision` to `allow` or `deny` and shows the result accordingly. |
| `{"subagent": {"description": text, "prompt": text, "steps": […], "output": text}}` | A call of the subagent tool (`Agent`) whose nested steps belong to that call. For `codex` the nested steps are on a thread of their own, which the board's agent ignores, as it ignores a real subagent's. |
| `{"wait": "message"}` | Waits for the next message from the board (a note typed into the live session, or the next prompt after the turn ended) and keeps its text in `message`. |
| `{"wait": {"file": name}}` | Waits until `fake.signal(name)` (a file in `signals/` of the state folder) appears. |
| `{"spawn": name}` | Starts two idle processes that the fake never tracks or kills: `<name>-child`, a child of the fake, and `<name>-orphan`, a grandchild whose parent has already exited. Their ids are in `fake.pid(...)`, so a spec can check that stopping the agent ended the whole tree. Each ends by itself after five minutes. |
| `{"mark": name}` | Leaves `marks/<name>` in the state folder, so a spec can tell that the script got there (`fake.hasMark(name)`). |
| `{"repeat": n, "as": "i", "steps": […]}` | Plays its steps `n` times, with the variable `i` (or the name in `as`) set to 1, 2, and so on. |
| `{"end": true}` | Ends the turn successfully. |
| `{"error": text}` | Ends the turn with an error. |
| `{"limit": {"resetsAt": seconds, "message": text}}` | Ends the turn on the provider's usage limit, with the reset time in Unix seconds (default 4,000,000,000). The board reads it as a rate limit. |
| `{"stop": true}` | Exits with code 0 at once, in the middle of the turn, with no end of turn. |
| `{"crash": {"code": 1, "stderr": text}}` | Writes `stderr` and exits with `code` at once. |

A script that runs out of steps ends the turn that is still open, and the fake then stays alive until the board closes its input, as the real CLI does. A step that is unknown, a variable that is not set, or a `"as"` output that is not JSON ends the fake with exit code 70 and the reason on stderr.

### Variables

<code v-pre>{{name}}</code> and <code v-pre>{{name.path}}</code> are replaced in the strings of a step. The fake sets these from the first message:

| Variable | Value |
| --- | --- |
| `project` | The project named in the first message (``--project "<name>"``, or ``project `<name>` ``). |
| `request` | The request ID of a planning session (`Q-1`). |
| `task` | The card the first message names (`board task #12`), or, in the run of an epic, the first card of its list (`1. #12 Title`). |
| `cards` | In the run of an epic, the numbers of the cards of its list, in order: <code v-pre>{{cards.0}}</code> is the first card, <code v-pre>{{cards.1}}</code> the second. |
| `prompt`, `message` | The first message, and the last message a `wait` took. |
| `session`, `cwd`, `state` | The session ID, the working folder, and the state folder. |
| `decision` | The board's decision after a `permission` step. |

`"as"` adds the parsed output of a command as a variable, so `{"run": "agboard … add … --json", "as": "card"}` is followed by <code v-pre>{"say": "Created #{{card.task.id}}"}</code>.

### How a script waits

The fakes advance on events, not on timers. `wait message` returns when a line arrives on stdin (or a request on the protocol), `wait file` watches the state folder, a question returns when the `agboard` command that asked it returns, and a permission returns when the board's answer arrives. Nothing sleeps or polls on a clock. Keep scripts the same way: wait on a message, a file, or an answer, never on time.

### Stopping and resuming

When the board stops a run it sends the agent an interrupt (a control request for Claude, `turn/interrupt` for Codex, `session/cancel` for a provider). The fake answers it the way the real agent does, ends the turn as cancelled, kills the commands the script started, and skips the rest of the turn: steps are skipped up to the next `{"wait": "message"}`. A launch that follows, such as the run the board starts when the person resumes, is a new process that matches a session of the script, usually one with `"when": {"resumed": true}`. The script `stop-and-resume.json` shows both.

## The scripts

| Script | What it does |
| --- | --- |
| `default` | The script of every launch that chose none. A planning session files one card in the Backlog (Todo for a request that goes on to implementation); a resumed session says so and ends; an execution session works, checks its condition, registers the final result, and ends, so the card completes by itself. |
| `quiet` | Starts and ends the turn, doing nothing. For the captures. |
| `chat-plain` | A run you can talk to: it greets, waits for a note, answers it, and ends its turn. Used by `run-log/chat.spec.ts`, `run-log/runs.spec.ts`, and `run-log/switching.spec.ts`. |
| `chat-many` | A long log: 24 steps, then three more after `fake.signal('go')`. |
| `switching` | The live session of `run-log/switching.spec.ts`. |
| `question` | Asks a decision and waits for the answer, then registers its result. |
| `request-to-done` | The completion smoke spec: a planning session files an epic with one Backlog card (a condition, an intermediate and a final planned result); the execution session delivers the first result, holds until signalled, checks the condition, asks a question, and on the answer registers the final result. |
| `epic-session` | The epic-session smoke spec: one session runs an epic of two cards in two waves. It does the first card, holds until signalled, takes up the second, asks a question, and on the answer finishes it. |
| `permission` | Asks the board for permission to run a command and reports the decision. |
| `subagent` | Hands part of its work to a subagent. |
| `usage-limit` | Works a little, then hits the usage limit. |
| `crash` | Works a little, then exits with code 3. |
| `process-tree` | Starts a child and an orphaned grandchild, then waits until the board stops it. For `scripts/ci/run-smoke.mjs`, which checks on Windows that a stop ends the whole tree. |
| `stop-and-resume` | Waits until the board stops it; a launch that resumes says so. |
| `recovery-ends-early` | The recovery smoke spec: does a little work and ends its turn without meeting the card's condition, so the run stops as ended with conditions unmet. |
| `recovery-finish` | The recovery smoke spec: an execution session that takes a card over, meets its condition, and delivers the final result; a planning session files one Backlog card. |
| `orchestrator-chat` | Not an agent the board started: a person's own `claude` chat that files an orchestrator request and runs `orchestrate rm 1` on signals. See below. |

### A person's own chat

An orchestrator chat is a session the person opened, not one the board started. `claude chat --var project=<name>` runs a script as such a chat: the process is named after the tool (the board finds it from the processes above the `agboard` command), writes no protocol output, and plays only the `run`, `wait`, `mark`, `stop`, and `crash` steps. `phone/orchestrator.spec.ts` starts it with `spawn(path.join(fake.bin, 'claude'), ['chat', '--var', `project=${project}`])` and drives it with `fake.signal` and `fake.output`.

## State folder

The fakes keep everything in the state folder (`fake-state/` below the folder given to `installFakeAgents`), which the wrappers pass in `AGBOARD_FAKE_STATE`:

| File | Content |
| --- | --- |
| `script`, `script.<agent>` | The script choice. |
| `signals/`, `marks/`, `outputs/` | The files of `signal`, `mark`, and `save`. |
| `launches.jsonl`, `messages.jsonl` | The launches and the messages taken. |
| `tools/agboard` | A link to the binary, put first on the `PATH` of `run` steps. |
| `<agent>.log`, `<agent>.installed`, `<agent>.market`, `<agent>.trusted`, `<agent>.fail`, `trust-writes.log` | The plugin commands' log and state. |

## Change the fakes

When the board starts to read another line of a CLI, teach the fake that line in the adapter file (`fake-claude.mjs`, `fake-codex.mjs`, or `fake-provider.mjs`), not in a spec. The three adapters implement one small interface that `engine.mjs` plays the steps through (`say`, `toolCall`, `toolResult`, `permission`, `end`, `fail`, `limit`, `stop`, `crash`, `nextMessage`, `onInterrupt`), so a new kind of step is added once in `engine.mjs` and an adapter only maps it onto its protocol. Check what the real CLI prints in `tests/fixtures/acp/` and the translators under `src/system/providers/acp_agent/`. A new script needs no code: add the JSON file and choose it with `useScript`.
