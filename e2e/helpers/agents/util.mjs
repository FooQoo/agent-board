// Small pieces the fake agent CLIs share: where their state lives, writing lines that are flushed
// before the process exits, waiting for a file without a sleep loop, and running a board command.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

/** The folder the installer made for the fake CLIs (see install.mjs). */
export function stateDir() {
  const dir = process.env.AGBOARD_FAKE_STATE;
  if (!dir) throw new Error('AGBOARD_FAKE_STATE is not set; the fake CLIs are started through the wrappers that install.mjs writes');
  return dir;
}

/** Where a spec puts a file to let a waiting script go on (`{"wait": {"file": "go"}}`). */
export const signalFile = (name) => path.join(stateDir(), 'signals', name);

/** Where a script leaves a file to tell a spec it reached a point (`{"mark": "name"}`). */
export const markFile = (name) => path.join(stateDir(), 'marks', name);

export class AbortedError extends Error {
  constructor() {
    super('aborted');
    this.name = 'AbortedError';
  }
}

/** Writes one JSON line to stdout. */
export function emit(value) {
  process.stdout.write(`${JSON.stringify(value)}\n`);
}

const children = new Set();

/** Kills what the script started, once the process ends. */
export function killChildren() {
  for (const child of children) {
    try {
      process.kill(-child.pid, 'SIGTERM');
    } catch {
      // already gone
    }
  }
}

/** Ends the process after what it wrote has left the pipes. */
export function exitAfterFlush(code, stderrText) {
  killChildren();
  const finish = () => process.stdout.write('', () => process.exit(code));
  if (stderrText) process.stderr.write(`${stderrText}\n`, finish);
  else finish();
}

/**
 * Resolves when `file` exists. The folder is watched before the file is looked for, so a file that appears at
 * any moment is seen; there is no polling.
 */
export function waitForFile(file, signal) {
  return new Promise((resolve, reject) => {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    let watcher;
    const finish = (error) => {
      watcher?.close();
      signal?.removeEventListener('abort', onAbort);
      if (error) reject(error);
      else resolve();
    };
    const onAbort = () => finish(new AbortedError());
    const check = () => {
      if (fs.existsSync(file)) finish();
    };
    if (signal?.aborted) return finish(new AbortedError());
    signal?.addEventListener('abort', onAbort);
    watcher = fs.watch(path.dirname(file), check);
    check();
  });
}

/** Quotes `text` as one word for `sh`. */
export function shellQuote(text) {
  return `'${String(text).replaceAll("'", "'\\''")}'`;
}

/**
 * Runs `command` with `sh -c` and resolves with its exit code and output. `agboard` in the command is the
 * binary the installer was given, and the session's own environment (its connection, the data area) is passed on,
 * so the command acts on the board as the real agent's command does. An abort kills the command.
 */
export function runCommand(command, { cwd, signal } = {}) {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) return reject(new AbortedError());
    const tools = path.join(stateDir(), 'tools');
    const child = spawn('sh', ['-c', command], {
      cwd,
      detached: true,
      stdio: ['ignore', 'pipe', 'pipe'],
      env: {
        ...process.env,
        PATH: `${tools}${path.delimiter}${process.env.PATH ?? ''}`,
        // A command that would start a server in the background must not: the board is already running.
        AGBOARD_AUTOSTART: '0',
        AGBOARD_OPEN_BROWSER: '0',
      },
    });
    children.add(child);
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (chunk) => (stdout += chunk));
    child.stderr.on('data', (chunk) => (stderr += chunk));
    const onAbort = () => {
      try {
        process.kill(-child.pid, 'SIGTERM');
      } catch {
        // already gone
      }
    };
    signal?.addEventListener('abort', onAbort);
    child.on('error', (error) => {
      children.delete(child);
      reject(error);
    });
    child.on('close', (code) => {
      children.delete(child);
      signal?.removeEventListener('abort', onAbort);
      if (signal?.aborted) reject(new AbortedError());
      else resolve({ code: code ?? 1, stdout, stderr });
    });
  });
}

/** Appends what a CLI was started with to `launches.jsonl`, which specs read back (`launches()` in install.mjs). */
export function recordLaunch(agent, entry) {
  fs.appendFileSync(path.join(stateDir(), 'launches.jsonl'), `${JSON.stringify({ agent, ...entry })}\n`);
}

/** Appends a message the CLI received (the first prompt, or a note) to `messages.jsonl`, which specs read back. */
export function recordMessage(agent, text) {
  fs.appendFileSync(path.join(stateDir(), 'messages.jsonl'), `${JSON.stringify({ agent, text })}\n`);
}

/** Reads a stream as lines; `onLine` gets each one, `onEnd` runs once after the last. */
export function readLines(stream, onLine, onEnd) {
  let buffer = '';
  stream.setEncoding('utf8');
  stream.on('data', (chunk) => {
    buffer += chunk;
    let at = buffer.indexOf('\n');
    while (at >= 0) {
      const line = buffer.slice(0, at);
      buffer = buffer.slice(at + 1);
      if (line.trim() !== '') onLine(line);
      at = buffer.indexOf('\n');
    }
  });
  stream.on('end', () => {
    if (buffer.trim() !== '') onLine(buffer);
    onEnd();
  });
}

/** A queue of messages with waiters: `push` hands a message to the oldest waiter or keeps it. */
export class Mailbox {
  constructor() {
    this.items = [];
    this.waiters = [];
    this.closed = false;
  }

  push(item) {
    const waiter = this.waiters.shift();
    if (waiter) waiter.resolve(item);
    else this.items.push(item);
  }

  close() {
    this.closed = true;
    for (const waiter of this.waiters.splice(0)) waiter.resolve(null);
  }

  next(signal) {
    if (this.items.length > 0) return Promise.resolve(this.items.shift());
    if (this.closed) return Promise.resolve(null);
    if (signal?.aborted) return Promise.reject(new AbortedError());
    return new Promise((resolve, reject) => {
      const waiter = {
        resolve: (item) => {
          signal?.removeEventListener('abort', onAbort);
          resolve(item);
        },
      };
      const onAbort = () => {
        this.waiters.splice(this.waiters.indexOf(waiter), 1);
        reject(new AbortedError());
      };
      signal?.addEventListener('abort', onAbort);
      this.waiters.push(waiter);
    });
  }
}

/** Where a script leaves the process id of a process it started (`{"spawn": "name"}`), so a spec can check it ended. */
export const pidFile = (name) => path.join(stateDir(), 'pids', name);

// Ends by itself after five minutes, so a test that fails halfway leaves nothing running for long.
// On Windows Node ends a child that is not detached when its parent exits, which would do the stop's work for it. A
// detached child stays in the job of whoever started the agent. On unix it would leave the process group, so it is not.
const DETACHED = process.platform === 'win32';
const IDLE = 'setInterval(() => {}, 1000); setTimeout(() => process.exit(0), 300000)';

/**
 * Starts two idle processes below this one and resolves once both have written their ids:
 * `<name>-child`, a child that stays, and `<name>-orphan`, a grandchild whose parent has already exited. Nothing
 * here is tracked or killed by the fake: only whoever stops the agent's process tree ends them.
 */
export async function spawnTree(name) {
  const dir = path.dirname(pidFile(name));
  fs.mkdirSync(dir, { recursive: true });
  const idle = spawn(process.execPath, ['-e', IDLE], { stdio: 'ignore', detached: DETACHED });
  idle.unref();
  fs.writeFileSync(pidFile(`${name}-child`), String(idle.pid));
  const parent = [
    "const { spawn } = require('node:child_process');",
    "const fs = require('node:fs');",
    `const orphan = spawn(process.execPath, ['-e', ${JSON.stringify(IDLE)}], { stdio: 'ignore', detached: ${DETACHED} });`,
    `fs.writeFileSync(${JSON.stringify(pidFile(`${name}-orphan`))}, String(orphan.pid));`,
    'orphan.unref();',
  ].join('\n');
  const helper = spawn(process.execPath, ['-e', parent], { stdio: 'ignore' });
  await new Promise((resolve, reject) => {
    helper.on('error', reject);
    helper.on('exit', resolve);
  });
}
