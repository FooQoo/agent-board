#!/usr/bin/env node
// Checks `agboard setup`, `agboard update`, and `agboard hook` of a built `agboard` on this
// machine, end to end:
//
// - setup finds the agent commands on PATH (on Windows the `.cmd` and `.exe` files), installs
//   the plugin with them, and trusts the Codex hooks; update moves an older plugin to this
//   version; an agent whose command is missing is reported with what to install.
// - the hook, started from another folder, finds the project from the folder the agent works
//   in, and gives the progress table with the project's task in progress; from the agent's own
//   folder it finds the same project.
//
// The agents are scripts/ci/fake-agent.mjs, the only `claude` and `codex` on PATH, so nothing
// reaches a real agent or the network. The data area, the agents' settings folders, and the
// project folder are in a temporary folder whose path has spaces and Japanese.
//
// Usage: node scripts/ci/setup-hook-smoke.mjs <path to agboard>

import { execFile, spawn } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const run = promisify(execFile);
if (!process.argv[2]) {
  console.error('Usage: node scripts/ci/setup-hook-smoke.mjs <path to agboard>');
  process.exit(2);
}
const binary = resolve(process.argv[2]);
const windows = process.platform === 'win32';
const fake = join(dirname(fileURLToPath(import.meta.url)), 'fake-agent.mjs');

const root = mkdtempSync(join(tmpdir(), 'agboard hook '));
const home = join(root, 'データ ホーム');
const bin = join(root, 'エージェント bin');
const state = join(root, 'state');
const codexHome = join(root, 'codex home');
const claudeHome = join(root, 'claude home');
const folder = join(root, '作業 フォルダ');
const deep = join(folder, '子 フォルダ', '深い');
const elsewhere = join(root, '別の フォルダ');
for (const dir of [bin, state, codexHome, claudeHome, deep, elsewhere]) mkdirSync(dir, { recursive: true });
writeFileSync(join(codexHome, 'config.toml'), 'sandbox_mode = "workspace-write"\n');

const project = 'フック プロジェクト';
const version = (await agboard(['--version'], {})).trim().split(/\s+/).pop();

/** Puts a `claude` and a `codex` command into `bin` that run the fake with Node. */
function installFakes() {
  for (const agent of ['claude', 'codex']) {
    if (windows) {
      writeFileSync(join(bin, `${agent}.cmd`), `@"${process.execPath}" "${fake}" ${agent} %*\r\n`);
    } else {
      const path = join(bin, agent);
      writeFileSync(path, `#!/bin/sh\nexec "${process.execPath}" "${fake}" ${agent} "$@"\n`);
      chmodSync(path, 0o755);
    }
  }
}

function environment(path) {
  const env = {
    ...process.env,
    PATH: path,
    AGBOARD_HOME: home,
    AGBOARD_AUTOSTART: '0',
    AGBOARD_OPEN_BROWSER: '0',
    CODEX_HOME: codexHome,
    CLAUDE_CONFIG_DIR: claudeHome,
    FAKE_AGENT_STATE: state,
    FAKE_AGENT_VERSION: version,
  };
  // Windows keeps the variable as `Path`; one spelling only, so the one above is used.
  for (const name of Object.keys(env)) if (name !== 'PATH' && name.toUpperCase() === 'PATH') delete env[name];
  return env;
}

/** The system folders only: what Windows needs to run a `.cmd` file, and no agent. */
const systemPath = windows ? [join(process.env.SystemRoot ?? 'C:\\Windows', 'System32'), process.env.SystemRoot ?? 'C:\\Windows'].join(delimiter) : '/usr/bin:/bin';

async function agboard(args, env, cwd = root) {
  try {
    const { stdout } = await run(binary, args, { env: { ...process.env, ...env }, cwd, maxBuffer: 16 * 1024 * 1024 });
    return stdout;
  } catch (error) {
    if (error.stdout && error.code === 1 && args.includes('setup')) return error.stdout;
    throw new Error(`agboard ${args.join(' ')} failed: ${error.stderr || error.message}`);
  }
}

/** Runs the hook with `input` on its standard input, from the folder `cwd`. */
function hook(input, cwd) {
  return new Promise((done, fail) => {
    const child = spawn(binary, ['hook', '--agent', 'claude'], { env: environment(systemPath), cwd, stdio: ['pipe', 'pipe', 'pipe'] });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (chunk) => {
      stdout += chunk.toString('utf8');
    });
    child.stderr.on('data', (chunk) => {
      stderr += chunk.toString('utf8');
    });
    child.once('error', fail);
    child.once('exit', (code) => (code === 0 ? done(stdout) : fail(new Error(`hook exited ${code}: ${stderr}`))));
    child.stdin.end(JSON.stringify(input));
  });
}

function progressOf(output) {
  check(output.trim() !== '', 'the hook printed nothing');
  const context = JSON.parse(output).hookSpecificOutput?.additionalContext ?? '';
  check(context.startsWith('AGBOARD_PROGRESS\n'), `the hook gave no progress table: ${context.slice(0, 400)}`);
  return JSON.parse(context.slice('AGBOARD_PROGRESS\n'.length).split('\n')[0]);
}

function check(condition, message) {
  if (!condition) throw new Error(message);
}

function step(text) {
  console.log(`- ${text}`);
}

function agentOf(report, name) {
  const found = report.agents?.find((agent) => agent.agent === name);
  check(found, `setup reported nothing for ${name}: ${JSON.stringify(report)}`);
  return found;
}

const log = (agent) => readFileSync(join(state, `${agent}.log`), 'utf8').trim().split('\n');

try {
  installFakes();
  const withAgents = environment([bin, systemPath].join(delimiter));

  step('setup reports an agent whose command is not on PATH');
  const missing = JSON.parse(await agboard(['--json', 'setup', '--agent', 'all', '--yes'], environment(systemPath)));
  for (const name of ['claude', 'codex']) {
    const agent = agentOf(missing, name);
    check(agent.status === 'skipped', `${name} was ${agent.status} without its command`);
    check(String(agent.reason).includes(`${name} command was not found on PATH`), `${name}: ${agent.reason}`);
  }

  step('setup installs the plugin with the agents found on PATH');
  const installed = JSON.parse(await agboard(['--json', 'setup', '--agent', 'all', '--yes'], withAgents));
  for (const name of ['claude', 'codex']) {
    const agent = agentOf(installed, name);
    check(agent.status === 'updated', `${name} was ${agent.status}: ${JSON.stringify(agent)}`);
    check(readFileSync(join(state, `${name}.installed`), 'utf8') === version, `${name} has no plugin ${version}`);
  }
  check(agentOf(installed, 'codex').trustedHooks === 2, 'the Codex hooks were not trusted');
  check(log('claude').some((line) => line.startsWith('plugin install agboard@agboard')), `claude was asked: ${log('claude')}`);

  step('update moves an older plugin to this version');
  for (const name of ['claude', 'codex']) writeFileSync(join(state, `${name}.installed`), '0.0.1');
  const updated = JSON.parse(await agboard(['--json', 'update', '--yes'], withAgents));
  for (const name of ['claude', 'codex']) {
    const agent = agentOf(updated, name);
    check(agent.status === 'updated', `${name} update was ${agent.status}`);
    check(readFileSync(join(state, `${name}.installed`), 'utf8') === version, `${name} was not updated to ${version}`);
  }

  step('the hook finds the project of the folder the agent works in');
  await agboard(['project', 'create', project], environment(systemPath), folder);
  await agboard(['--project', project, 'add', '画面の 作業 です', '--assignee', 'human', '--actor', 'human'], environment(systemPath), folder);
  await agboard(['--project', project, 'mv', '1', 'doing', '--actor', 'human', '--reason', 'Start'], environment(systemPath), folder);
  const fromElsewhere = progressOf(await hook({ hook_event_name: 'SessionStart', cwd: deep }, elsewhere));
  check(fromElsewhere.project?.name === project, `the hook found ${fromElsewhere.project?.name}`);
  const inProgress = [...(fromElsewhere.unassigned ?? []), ...(fromElsewhere.epics ?? []).flatMap((epic) => epic.tasks ?? [])];
  check(inProgress.some((task) => task.title === '画面の 作業 です'), `the progress table has no task in progress: ${JSON.stringify(fromElsewhere)}`);

  step('the hook finds the same project from the agent\'s own folder');
  const fromInside = progressOf(await hook({ hook_event_name: 'SessionStart' }, deep));
  check(fromInside.project?.name === project, `the hook found ${fromInside.project?.name}`);

  step('the hook says nothing in a folder of no project');
  const outside = await hook({ hook_event_name: 'SessionStart', cwd: elsewhere }, elsewhere);
  check(outside.trim() === '', `the hook printed ${outside}`);

  console.log('The setup and hook smoke test passed.');
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
