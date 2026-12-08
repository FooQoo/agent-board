#!/usr/bin/env node
// Checks, with a built `agboard` on this machine, that the board starts an agent, stops it with
// every process it started, and runs the next card afterwards:
// - a run started from the board, stopped with the stop operation: the agent, its child, and a
//   grandchild whose parent has already exited are all gone, and the run has ended;
// - the same card runs again, and another run that ends abnormally (the agent exits with an
//   error) leaves its slot free, though the agent may run one session at a time;
// - the run log tells the person which permissions the run has, and why when the OS sandbox is
//   not used.
// The agents are the fake CLIs of e2e/helpers/agents (docs/dev/concepts/fake-agents.md); no
// real agent, account, or network is involved.
//
// The data area and the project folder have spaces and Japanese in their paths. The server
// listens on a port the system picks, and nothing outside a temporary folder is touched.
//
// Usage: node scripts/ci/run-smoke.mjs <path to agboard>

import { spawn, execFile } from 'node:child_process';
import { mkdtempSync, mkdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import { installFakeAgents } from '../../e2e/helpers/agents/install.mjs';

const run = promisify(execFile);
const binary = resolve(process.argv[2] ?? '');
if (!process.argv[2]) {
  console.error('Usage: node scripts/ci/run-smoke.mjs <path to agboard>');
  process.exit(2);
}

const root = mkdtempSync(join(tmpdir(), 'agboard run smoke '));
const home = join(root, 'データ ホーム');
const folder = join(root, '作業 フォルダ');
const fakeDir = join(root, 'フェイク agents');
mkdirSync(folder, { recursive: true });
mkdirSync(fakeDir, { recursive: true });
const project = '実行 スモーク';
const fake = installFakeAgents(fakeDir, { binary });
// Windows names the variable `Path`, and a second key `PATH` would not replace it.
const pathKey = Object.keys(process.env).find((key) => key.toLowerCase() === 'path') ?? 'PATH';
const env = {
  ...process.env,
  [pathKey]: fake.env.PATH,
  AGBOARD_HOME: home,
  AGBOARD_AUTOSTART: '0',
  AGBOARD_OPEN_BROWSER: '0',
  AGBOARD_WATCH: 'poll',
  // The board must not resume a stopped or crashed run by itself while the test looks at it.
  AGBOARD_RECOVERY_DELAY_SECS: '86400',
};

function step(text) {
  console.log(`- ${text}`);
}

function check(condition, message) {
  if (!condition) throw new Error(message);
}

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

async function cli(...args) {
  try {
    const { stdout } = await run(binary, ['--json', ...args], { env, cwd: folder, maxBuffer: 16 * 1024 * 1024 });
    return stdout.trim() === '' ? null : JSON.parse(stdout);
  } catch (error) {
    throw new Error(`agboard ${args.join(' ')} failed: ${error.stderr || error.message}`);
  }
}

/** Starts `agboard serve` on a free port and resolves with its process, address, and what it wrote to stderr. */
function startServe() {
  const child = spawn(binary, ['--json', 'serve', '--port', '0'], { env, cwd: folder, stdio: ['ignore', 'pipe', 'pipe'] });
  const output = { stderr: '' };
  child.stderr.on('data', (chunk) => {
    output.stderr += chunk.toString('utf8');
  });
  return new Promise((done, fail) => {
    let stdout = '';
    const timer = setTimeout(() => fail(new Error(`serve did not start in time: ${output.stderr}`)), 60_000);
    child.stdout.on('data', (chunk) => {
      stdout += chunk.toString('utf8');
      const line = stdout.split('\n').find((text) => text.includes('"url"'));
      if (line) {
        clearTimeout(timer);
        done({ child, output, url: JSON.parse(line).url.replace(/\/$/, '') });
      }
    });
    child.once('exit', (code) => {
      clearTimeout(timer);
      fail(new Error(`serve exited (${code}) before it was ready: ${output.stderr}`));
    });
  });
}

/** The board's API as the page calls it: same origin, with the page's write token. */
async function openBoard(url) {
  const page = await fetch(`${url}/`);
  check(page.ok, `GET / answered ${page.status}`);
  const token = /<meta name="agboard-token" content="([^"]+)"/.exec(await page.text())?.[1];
  check(token, 'the board page has no write token');
  const origin = new URL(url).origin;
  return async (method, path, body) => {
    const response = await fetch(`${url}${path}`, {
      method,
      headers: {
        Origin: origin,
        'Sec-Fetch-Site': 'same-origin',
        'X-Agboard-Token': token,
        ...(body ? { 'Content-Type': 'application/json' } : {}),
      },
      body: body ? JSON.stringify(body) : undefined,
    });
    const text = await response.text();
    if (!response.ok) throw new Error(`${method} ${path} answered ${response.status}: ${text}`);
    return text === '' ? null : JSON.parse(text);
  };
}

/** Waits until `probe` returns something other than false or undefined, and returns it. */
async function eventually(probe, message, within = 60_000) {
  const deadline = Date.now() + within;
  while (Date.now() < deadline) {
    const found = await probe();
    if (found) return found;
    await sleep(200);
  }
  throw new Error(message);
}

/** Whether a process with this id exists. */
function alive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === 'EPERM';
  }
}

let serve;
try {
  step(`data area: ${home}`);
  await cli('project', 'create', project);
  await cli('project', 'bind', project, '--folder', folder);
  const { projects } = await cli('project', 'ls');
  const id = projects.find((entry) => entry.name === project)?.id;
  check(id, 'the project is not listed');

  step('start the server with the fake agents first on PATH');
  serve = await startServe();
  const call = await openBoard(serve.url);

  step('give the first agent the Claude Code tool and one session at a time');
  const { agentId } = await call('POST', `/api/projects/${id}/agents/first`);
  check(agentId, 'no first agent was made');
  await call('PATCH', `/api/projects/${id}/agents/${agentId}`, { tool: 'claude-code', maxSessions: 1 });

  const card = async (title) => {
    const created = await call('POST', `/api/projects/${id}/tasks`, { title, body: title, acceptance: [{ id: 'AC-1', text: 'The agent runs.', done: false }], assignee: 'ai' });
    return created.task?.id ?? created.id;
  };
  const treeCard = await card('プロセスの木');
  const crashCard = await card('異常終了');

  const runState = (taskId) => call('GET', `/api/projects/${id}/tasks/${taskId}/run`);
  const begin = async (taskId, script) => {
    fake.reset();
    fake.useScript(script);
    await call('POST', `/api/projects/${id}/tasks/${taskId}/run`, {});
  };
  const start = async (taskId, script) => {
    await begin(taskId, script);
    return eventually(async () => {
      const state = await runState(taskId);
      return state.state === 'running' && state.session?.pid ? state : false;
    }, `the run of card ${taskId} did not start`);
  };

  /** Starts the tree script on a card and returns the ids of everything it started. */
  const startTree = async (taskId) => {
    const running = await start(taskId, 'process-tree');
    await eventually(() => fake.hasMark('tree-ready'), 'the agent did not start its tools');
    const pids = { agent: running.session.pid, child: fake.pid('tree-child'), orphan: fake.pid('tree-orphan') };
    check(pids.child && pids.orphan, `the tools were not recorded: ${JSON.stringify(pids)}`);
    for (const [name, pid] of Object.entries(pids)) check(alive(pid), `the ${name} (${pid}) is not running`);
    return { pids, workId: running.workId };
  };

  /** Stops the run of a card with the board's stop operation and checks that nothing is left. */
  const stopTree = async (taskId, pids) => {
    const stopped = await call('POST', `/api/projects/${id}/tasks/${taskId}/run/stop`, {});
    check(stopped.stopped === true, `the stop answered ${JSON.stringify(stopped)}`);
    await eventually(async () => (await runState(taskId)).state === 'ended', `the run is still ${(await runState(taskId)).state} after the stop: ${JSON.stringify(stopped)}`, 30_000);
    for (const [name, pid] of Object.entries(pids)) {
      await eventually(() => !alive(pid), `the ${name} (${pid}) is still running after the stop`, 30_000);
    }
  };

  step('run a card whose agent starts a child and a grandchild, then stop it');
  const first = await startTree(treeCard);
  step(`stop it: the agent, its child, and the grandchild whose parent exited all end (${JSON.stringify(first.pids)})`);
  await stopTree(treeCard, first.pids);

  step('the log of the run says which permissions it has');
  const log = await readLog(serve.url, id, treeCard, first.workId);
  const note = /Permissions: [^"]*/.exec(log)?.[0];
  check(note, `the run log has no permissions line:\n${log.slice(0, 2000)}`);
  console.log(`  ${note.slice(0, 160)}`);
  if (process.platform === 'win32') {
    check(/without the OS sandbox \(the platform has no supported sandbox\)/.test(note), `Windows has no sandbox, and the log says: ${note}`);
  }

  step('run the same card again, with the slot the stop released, and stop it again');
  const second = await startTree(treeCard);
  await stopTree(treeCard, second.pids);

  step('run a card whose agent exits with an error');
  await begin(crashCard, 'crash');
  const ended = await eventually(async () => {
    const state = await runState(crashCard);
    return state.endedAt && state.session === null ? state : false;
  }, 'the run that exits with an error did not end');
  check(ended.exitCode !== 0, `the crashed run reports exit code ${ended.exitCode}`);
  // The board retries a failed run after a few seconds; stopping the waiting retry keeps it out of the next step.
  await call('POST', `/api/projects/${id}/tasks/${crashCard}/run/stop`, {});

  step('the next run starts: the slot of the crashed run was released');
  const third = await startTree(treeCard);
  await stopTree(treeCard, third.pids);

  console.log('The run smoke test passed.');
} finally {
  if (serve && serve.child.exitCode === null) {
    await cli('stop').catch(() => undefined);
    await sleep(500);
    if (serve.child.exitCode === null) serve.child.kill();
  }
  rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}

/** The text of a run's log: the board streams it as server-sent events, which end for a run that has ended. */
async function readLog(url, projectId, taskId, workId) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 20_000);
  let text = '';
  try {
    const response = await fetch(`${url}/api/projects/${projectId}/tasks/${taskId}/run/log?workId=${workId}`, { signal: controller.signal });
    check(response.ok, `the run log answered ${response.status}`);
    for await (const chunk of response.body) {
      text += Buffer.from(chunk).toString('utf8');
      if (/^event: end/m.test(text)) break;
    }
  } catch (error) {
    if (error.name !== 'AbortError') throw error;
  } finally {
    clearTimeout(timer);
    controller.abort();
  }
  return text;
}
