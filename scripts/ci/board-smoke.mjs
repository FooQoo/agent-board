#!/usr/bin/env node
// Checks the basic operations of a built `agboard` on this machine, end to end:
// the server starts, the board page is served, cards are read and written from the
// command line and from the board's API the page uses, saves that happen at the same
// time all land, and everything reads back after `agboard stop` and a new server.
//
// The data area and the project folder have spaces and Japanese in their paths. The
// server listens on a port the system picks, and nothing outside a temporary folder is
// touched.
//
// Usage: node scripts/ci/board-smoke.mjs <path to agboard>

import { spawn, execFile } from 'node:child_process';
import { mkdtempSync, mkdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';

const run = promisify(execFile);
const binary = resolve(process.argv[2] ?? '');
if (!process.argv[2]) {
  console.error('Usage: node scripts/ci/board-smoke.mjs <path to agboard>');
  process.exit(2);
}

const root = mkdtempSync(join(tmpdir(), 'agboard smoke '));
const home = join(root, 'データ ホーム');
const folder = join(root, '作業 フォルダ');
mkdirSync(folder, { recursive: true });
const project = 'スモーク プロジェクト';
const env = {
  ...process.env,
  AGBOARD_HOME: home,
  AGBOARD_AUTOSTART: '0',
  AGBOARD_OPEN_BROWSER: '0',
  AGBOARD_WATCH: 'poll',
};

function step(text) {
  console.log(`- ${text}`);
}

function check(condition, message) {
  if (!condition) throw new Error(message);
}

async function cli(...args) {
  try {
    const { stdout } = await run(binary, ['--json', ...args], { env, cwd: folder, maxBuffer: 16 * 1024 * 1024 });
    return stdout.trim() === '' ? null : JSON.parse(stdout);
  } catch (error) {
    throw new Error(`agboard ${args.join(' ')} failed: ${error.stderr || error.message}`);
  }
}

/** Starts `agboard serve` on a free port and resolves with its process and address. */
function startServe() {
  const child = spawn(binary, ['--json', 'serve', '--port', '0'], { env, cwd: folder, stdio: ['ignore', 'pipe', 'pipe'] });
  let stderr = '';
  child.stderr.on('data', (chunk) => {
    stderr += chunk.toString('utf8');
  });
  return new Promise((done, fail) => {
    let stdout = '';
    const timer = setTimeout(() => fail(new Error(`serve did not start in time: ${stderr}`)), 60_000);
    child.stdout.on('data', (chunk) => {
      stdout += chunk.toString('utf8');
      const line = stdout.split('\n').find((text) => text.includes('"url"'));
      if (line) {
        clearTimeout(timer);
        done({ child, url: JSON.parse(line).url.replace(/\/$/, '') });
      }
    });
    child.once('exit', (code) => {
      clearTimeout(timer);
      fail(new Error(`serve exited (${code}) before it was ready: ${stderr}`));
    });
  });
}

function exited(child, within) {
  if (child.exitCode !== null || child.signalCode !== null) return Promise.resolve(true);
  return new Promise((done) => {
    const timer = setTimeout(() => done(false), within);
    child.once('exit', () => {
      clearTimeout(timer);
      done(true);
    });
  });
}

/** The board's API as the page calls it: same origin, with the page's write token. */
function api(url, token) {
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

async function openBoard(url) {
  const page = await fetch(`${url}/`);
  check(page.ok, `GET / answered ${page.status}`);
  const html = await page.text();
  const token = /<meta name="agboard-token" content="([^"]+)"/.exec(html)?.[1];
  check(token, 'the board page has no write token');
  const script = /<script[^>]+src="([^"]+)"/.exec(html)?.[1];
  check(script, 'the board page loads no script');
  const asset = await fetch(new URL(script, `${url}/`));
  check(asset.ok, `the board script answered ${asset.status}`);
  return api(url, token);
}

/** Waits until `probe` resolves true: the server sees a file the command wrote at its next look. */
async function eventually(probe, message) {
  const deadline = Date.now() + 15_000;
  while (Date.now() < deadline) {
    if (await probe()) return;
    await new Promise((done) => setTimeout(done, 200));
  }
  throw new Error(message);
}

async function titles(call, id) {
  const summary = await call('GET', `/api/projects/${id}/summary`);
  return summary.tasks.map((task) => task.title).sort();
}

let serve;
try {
  step(`data area: ${home}`);
  await cli('project', 'create', project);
  await cli('project', 'bind', project, '--folder', folder);
  const { projects } = await cli('project', 'ls');
  const id = projects.find((entry) => entry.name === project)?.id;
  check(id, 'the project is not listed');

  step('start the server');
  serve = await startServe();
  let call = await openBoard(serve.url);

  step('write a card from the command line and read it on the board');
  await cli('--project', project, 'add', 'コマンドのカード', '--assignee', 'human', '--actor', 'human');
  await eventually(async () => (await titles(call, id)).includes('コマンドのカード'), 'the board does not show the card the command added');

  step('write a card on the board and read it from the command line');
  const created = await call('POST', `/api/projects/${id}/tasks`, { title: '画面のカード', body: '本文 です', assignee: 'human' });
  const createdId = created.task?.id ?? created.id;
  check(createdId, `the created card has no id: ${JSON.stringify(created)}`);
  await call('POST', `/api/projects/${id}/tasks/${createdId}/move`, { taskStatus: 'doing' });
  const shown = await cli('--project', project, 'show', String(createdId));
  const shownTask = shown.task ?? shown;
  check(shownTask.title === '画面のカード', `show gave ${JSON.stringify(shown)}`);
  check(shownTask.taskStatus === 'doing', `the card moved on the board is ${shownTask.taskStatus}`);

  step('save from the command line and the board at the same time');
  const many = [];
  for (let n = 1; n <= 6; n += 1) {
    many.push(cli('--project', project, 'add', `同時 コマンド ${n}`, '--assignee', 'human', '--actor', 'human'));
    many.push(call('POST', `/api/projects/${id}/tasks`, { title: `同時 画面 ${n}`, body: '', assignee: 'human' }));
  }
  await Promise.all(many);
  const listed = await cli('--project', project, 'ls');
  const tasks = listed.tasks ?? listed;
  check(tasks.length === 14, `expected 14 cards, found ${tasks.length}`);
  check(new Set(tasks.map((task) => task.id)).size === 14, 'two cards share an id');
  await eventually(async () => (await titles(call, id)).length === 14, 'the board does not show all 14 cards');
  const before = await titles(call, id);

  step('stop the server with agboard stop');
  await cli('stop');
  check(await exited(serve.child, 15_000), 'the server did not exit after agboard stop');

  step('start a new server and read everything back');
  serve = await startServe();
  call = await openBoard(serve.url);
  const after = await titles(call, id);
  check(JSON.stringify(after) === JSON.stringify(before), `the board changed across the restart: ${after}`);
  const again = await cli('--project', project, 'show', String(createdId));
  check((again.task ?? again).taskStatus === 'doing', 'the moved card did not keep its lane');

  await cli('stop');
  check(await exited(serve.child, 15_000), 'the second server did not exit after agboard stop');
  serve = undefined;
  console.log('The board smoke test passed.');
} finally {
  if (serve && serve.child.exitCode === null) serve.child.kill();
  rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
