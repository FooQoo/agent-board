// The script reader and the step runner of the fake agent CLIs. A script (JSON or JSONL, see
// docs/dev/concepts/fake-agents.md) is a list of steps; the runner plays them through an `io` object that one
// protocol adapter (fake-claude.mjs, fake-codex.mjs, fake-provider.mjs) implements:
//
//   io.turnOpen                      a turn has started and not ended
//   io.session                       the session's id
//   io.nextMessage(signal)           the next message from the board (a prompt or a note); null when input closed
//   io.onInterrupt(fn)               the board asked to stop the turn; the adapter has answered it
//   io.say(text, parent)             an assistant message
//   io.toolCall({id, name, input, parent}) / io.toolResult({id, output, isError, parent})
//   io.permission({id, name, input}, signal)   ask the board; resolves true when it allowed
//   io.end() / io.fail(message) / io.limit({resetsAt, message})   how the turn ends
//   io.stop() / io.crash({code, stderr})       end the process
import fs from 'node:fs';
import path from 'node:path';
import { AbortedError, markFile, recordMessage, runCommand, shellQuote, signalFile, spawnTree, stateDir, waitForFile } from './util.mjs';

/** Reads a script file: a JSON object or array, or JSONL (one step per line). */
export function loadScript(file) {
  const text = fs.readFileSync(file, 'utf8');
  let value;
  if (file.endsWith('.jsonl')) {
    value = text
      .split('\n')
      .filter((line) => line.trim() !== '')
      .map((line, index) => {
        try {
          return JSON.parse(line);
        } catch (error) {
          throw new Error(`${file} line ${index + 1}: ${error.message}`);
        }
      });
  } else {
    try {
      value = JSON.parse(text);
    } catch (error) {
      throw new Error(`${file}: ${error.message}`);
    }
  }
  if (Array.isArray(value)) return { sessions: [{ steps: value }] };
  if (Array.isArray(value.sessions)) return value;
  if (Array.isArray(value.steps)) return { ...value, sessions: [{ steps: value.steps }] };
  throw new Error(`${file} is not a script: it needs "steps" or "sessions"`);
}

/** The file of a script named in the state folder (per agent first, then for all), the environment, or `default`. */
export function activeScript(agent) {
  const scripts = process.env.AGBOARD_FAKE_SCRIPTS;
  const read = (name) => {
    try {
      return fs.readFileSync(path.join(stateDir(), name), 'utf8').trim();
    } catch {
      return '';
    }
  };
  const name = read(`script.${agent}`) || read('script') || process.env.AGBOARD_FAKE_SCRIPT || 'default';
  const candidates = path.isAbsolute(name)
    ? [name]
    : [path.join(scripts ?? '', name), path.join(scripts ?? '', `${name}.json`), path.join(scripts ?? '', `${name}.jsonl`)];
  const file = candidates.find((candidate) => fs.existsSync(candidate) && fs.statSync(candidate).isFile());
  if (!file) throw new Error(`the fake agent has no script "${name}" (looked in ${scripts})`);
  return file;
}

/** The session entry that applies to a launch: the first whose `when` matches. */
function pickSession(script, launch) {
  return script.sessions.find(({ when = {} }) => {
    if (when.resumed !== undefined && when.resumed !== launch.resumed) return false;
    if (when.launch !== undefined && when.launch !== launch.number) return false;
    if (when.prompt !== undefined && !new RegExp(when.prompt, 's').test(launch.prompt)) return false;
    return true;
  });
}

/** `{{name}}` and `{{name.path}}` in strings, through arrays and objects. A name that is not set is an error. */
export function expand(value, vars) {
  if (typeof value === 'string') {
    return value.replace(/\{\{\s*([\w.]+)\s*\}\}/g, (_, name) => {
      let found = vars;
      for (const part of name.split('.')) found = found?.[part];
      if (found === undefined || found === null) throw new Error(`the script uses {{${name}}}, which is not set`);
      return typeof found === 'string' ? found : JSON.stringify(found);
    });
  }
  if (Array.isArray(value)) return value.map((item) => expand(item, vars));
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, expand(item, vars)]));
  return value;
}

/** What the first prompt tells: the project, the request, and the card the board named. */
function promptVars(prompt) {
  const vars = {};
  const project = /--project "([^"]+)"/.exec(prompt) ?? /project `([^`]+)`/.exec(prompt);
  if (project) vars.project = project[1];
  const request = /# Plan the request (\S+)/.exec(prompt);
  if (request) vars.request = request[1];
  // A card's run names its card; an epic's run lists its cards, and the first one is the one to work on.
  const task = /board task #(\d+)/.exec(prompt) ?? /^1\. #(\d+) /m.exec(prompt);
  if (task) vars.task = task[1];
  // An epic's run lists every card still to do; `{{cards.0}}` is the first card's number, `{{cards.1}}` the second's.
  const cards = [...prompt.matchAll(/^\d+\. #(\d+) /gm)].map((match) => match[1]);
  if (cards.length > 0) vars.cards = cards;
  return vars;
}

const STEP_KINDS = ['say', 'tool', 'run', 'question', 'result', 'permission', 'subagent', 'wait', 'mark', 'spawn', 'end', 'error', 'limit', 'stop', 'crash', 'repeat'];

/** Keeps what a command printed for the spec (`fake.output(name)`); the file appears whole or not at all. */
function saveOutput(name, output) {
  const dir = path.join(stateDir(), 'outputs');
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, `${name}.json`);
  fs.writeFileSync(`${file}.tmp`, JSON.stringify(output));
  fs.renameSync(`${file}.tmp`, file);
}

class Runner {
  constructor(io, vars, cwd, agent) {
    this.agent = agent;
    this.io = io;
    this.vars = vars;
    this.cwd = cwd;
    this.skipping = false;
    this.toolCount = 0;
    this.abort = new AbortController();
    io.onInterrupt(() => {
      this.skipping = true;
      this.abort.abort();
      this.abort = new AbortController();
    });
  }

  toolId() {
    this.toolCount += 1;
    return `fake-tool-${this.toolCount}`;
  }

  async steps(list, parent) {
    for (const raw of list) {
      const kind = STEP_KINDS.find((name) => name in raw);
      if (!kind) throw new Error(`a step needs one of ${STEP_KINDS.join(', ')}: ${JSON.stringify(raw)}`);
      // An interrupt abandons the rest of the turn: steps are skipped up to the next wait for a message.
      if (this.skipping && !(kind === 'wait' && raw.wait === 'message')) continue;
      if (kind === 'wait' && raw.wait === 'message') this.skipping = false;
      try {
        await this.step(kind, raw, parent);
      } catch (error) {
        if (error instanceof AbortedError) continue;
        throw error;
      }
    }
  }

  async step(kind, raw, parent) {
    const { io, vars } = this;
    const signal = this.abort.signal;
    switch (kind) {
      case 'say':
        return io.say(expand(raw.say, vars), parent);
      case 'tool': {
        const id = this.toolId();
        const input = expand(raw.input ?? {}, vars);
        io.toolCall({ id, name: raw.tool, input, parent });
        return io.toolResult({ id, output: expand(raw.output ?? 'ok', vars), isError: Boolean(raw.error), parent });
      }
      case 'run':
        return this.command(expand(raw.run, vars), raw, parent, signal);
      case 'question': {
        const request = expand(raw.question, vars);
        const task = raw.task === undefined ? vars.task : expand(raw.task, vars);
        const words = ['agboard', '--project', shellQuote(vars.project ?? ''), 'message', 'ask', '--actor', 'ai'];
        if (task !== undefined) words.push('--task', String(task));
        if (raw.wait === false) words.push('--no-wait');
        words.push('--kind', raw.kind ?? 'decision', '--questions-json', shellQuote(JSON.stringify(request)));
        return this.command(words.join(' '), raw, parent, signal);
      }
      case 'result': {
        const spec = expand(raw.result, vars);
        const task = spec.task ?? vars.task;
        if (task === undefined) throw new Error('a result step needs a task: set "task", or run in a session whose prompt names one');
        const words = ['agboard', '--project', shellQuote(vars.project ?? ''), 'result', 'add', String(task)];
        if (spec.plan) words.push('--plan', spec.plan);
        else if (spec.final !== false) words.push('--final');
        words.push('--summary', shellQuote(spec.summary ?? 'Done.'), '--actor', 'ai');
        return this.command(words.join(' '), raw, parent, signal);
      }
      case 'permission': {
        const spec = expand(raw.permission, vars);
        const id = this.toolId();
        const name = spec.tool ?? 'Bash';
        io.toolCall({ id, name, input: spec.input ?? {}, parent });
        const allowed = await io.permission({ id, name, input: spec.input ?? {} }, signal);
        vars.decision = allowed ? 'allow' : 'deny';
        return io.toolResult({ id, output: allowed ? 'ok' : 'denied', isError: !allowed, parent });
      }
      case 'subagent': {
        const spec = expand({ description: raw.subagent.description, prompt: raw.subagent.prompt }, vars);
        const id = this.toolId();
        io.toolCall({ id, name: 'Agent', input: { description: spec.description ?? 'Subagent', prompt: spec.prompt ?? '' }, parent });
        await this.steps(raw.subagent.steps ?? [], id);
        return io.toolResult({ id, output: expand(raw.subagent.output ?? 'done', vars), isError: false, parent });
      }
      case 'wait': {
        if (raw.wait === 'message') {
          const message = await io.nextMessage(signal);
          if (message === null) return new Promise(() => {});
          vars.message = message;
          recordMessage(this.agent, message);
          return undefined;
        }
        if (raw.wait?.file) return waitForFile(signalFile(expand(raw.wait.file, vars)), signal);
        throw new Error(`wait takes "message" or {"file": name}: ${JSON.stringify(raw.wait)}`);
      }
      case 'mark': {
        const file = markFile(expand(raw.mark, vars));
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, '');
        return undefined;
      }
      case 'spawn':
        return spawnTree(expand(raw.spawn, vars));
      case 'end':
        return io.end();
      case 'error':
        return io.fail(expand(raw.error, vars));
      case 'limit':
        return io.limit({ resetsAt: 4_000_000_000, message: "You've hit your limit", ...expand(raw.limit === true ? {} : raw.limit, vars) });
      case 'stop':
        return io.stop();
      case 'crash':
        return io.crash({ code: 1, stderr: 'the fake agent crashed', ...expand(raw.crash === true ? {} : raw.crash, vars) });
      case 'repeat': {
        const name = raw.as ?? 'i';
        for (let index = 1; index <= raw.repeat; index += 1) {
          vars[name] = String(index);
          await this.steps(raw.steps ?? [], parent);
        }
        return undefined;
      }
      default:
        throw new Error(`unknown step ${kind}`);
    }
  }

  /** A shell command as the Bash tool: the call, the real run, and its output as the result. */
  async command(command, raw, parent, signal) {
    const { io, vars } = this;
    const id = this.toolId();
    io.toolCall({ id, name: 'Bash', input: { command }, parent });
    const { code, stdout, stderr } = await runCommand(command, { cwd: this.cwd, signal });
    if (raw.as) {
      try {
        vars[raw.as] = JSON.parse(stdout);
      } catch {
        throw new Error(`"as": the output of \`${command}\` is not JSON: ${stdout}${stderr}`);
      }
    }
    if (raw.save) saveOutput(expand(raw.save, vars), { code, stdout, stderr });
    return io.toolResult({ id, output: `${stdout}${stderr}`.trim(), isError: code !== 0, parent });
  }
}

/**
 * Plays the script that matches the first message of the session. A script that runs out of steps ends the
 * turn that is still open; the process then waits for the board to close its input.
 */
export async function runScript(io, { agent, resumed: wasResumed, cwd = process.cwd(), vars: extra = {}, chat = false }) {
  const first = await io.nextMessage();
  if (first === null) return;
  if (!chat) recordMessage(agent, first);
  const resumed = typeof wasResumed === 'function' ? wasResumed() : wasResumed;
  const launchNumber = fs.existsSync(path.join(stateDir(), 'launches.jsonl'))
    ? fs.readFileSync(path.join(stateDir(), 'launches.jsonl'), 'utf8').split('\n').filter((line) => line.includes(`"agent":"${agent}"`)).length
    : 1;
  const vars = { prompt: first, message: first, session: io.session, cwd, state: stateDir(), ...promptVars(first), ...extra };
  const script = loadScript(activeScript(agent));
  const session = pickSession(script, { resumed, prompt: first, number: launchNumber });
  if (!session) throw new Error(`no session of the script matches this launch (resumed: ${resumed})`);
  const runner = new Runner(io, vars, cwd, agent);
  await runner.steps(session.steps);
  if (io.turnOpen && !runner.skipping) await io.end();
}
