#!/usr/bin/env node
// Checks `agboard setup` and `agboard hook` of a built `agboard` on this machine, end to end:
//
// - setup gives Codex and Claude Code access to the shared folder in their user settings;
// - the hook, started from another folder, finds the project from the folder the agent works
//   in, and gives the progress table with the project's task in progress; from the agent's own
//   folder it finds the same project.
//
// The data area, the agents' settings folders, and the project folder are in a temporary folder
// whose path has spaces and Japanese.
//
// Usage: node scripts/ci/setup-hook-smoke.mjs <path to agboard>

import { execFile, spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { promisify } from 'node:util';

const run = promisify(execFile);
if (!process.argv[2]) {
  console.error('Usage: node scripts/ci/setup-hook-smoke.mjs <path to agboard>');
  process.exit(2);
}
const binary = resolve(process.argv[2]);
const windows = process.platform === 'win32';

const root = mkdtempSync(join(tmpdir(), 'agboard hook '));
const home = join(root, 'データ ホーム');
const codexHome = join(root, 'codex home');
const claudeHome = join(root, 'claude home');
const folder = join(root, '作業 フォルダ');
const deep = join(folder, '子 フォルダ', '深い');
const elsewhere = join(root, '別の フォルダ');
for (const dir of [codexHome, claudeHome, deep, elsewhere]) mkdirSync(dir, { recursive: true });
writeFileSync(join(codexHome, 'config.toml'), 'sandbox_mode = "workspace-write"\n');

const project = 'フック プロジェクト';
function environment(path) {
  const env = {
    ...process.env,
    PATH: path,
    AGBOARD_HOME: home,
    AGBOARD_AUTOSTART: '0',
    AGBOARD_OPEN_BROWSER: '0',
    CODEX_HOME: codexHome,
    CLAUDE_CONFIG_DIR: claudeHome,
  };
  // Windows keeps the variable as `Path`; one spelling only, so the one above is used.
  for (const name of Object.keys(env)) if (name !== 'PATH' && name.toUpperCase() === 'PATH') delete env[name];
  return env;
}

/** The system folders only. */
const systemPath = windows ? [join(process.env.SystemRoot ?? 'C:\\Windows', 'System32'), process.env.SystemRoot ?? 'C:\\Windows'].join(delimiter) : '/usr/bin:/bin';

async function agboard(args, env, cwd = root) {
  try {
    const { stdout } = await run(binary, args, { env: { ...process.env, ...env }, cwd, maxBuffer: 16 * 1024 * 1024 });
    return stdout;
  } catch (error) {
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

try {
  step('setup gives both agents access to the shared folder');
  const report = JSON.parse(await agboard(['--json', 'setup', '--agent', 'all', '--yes'], environment(systemPath)));
  for (const name of ['claude', 'codex']) {
    const agent = agentOf(report, name);
    check(agent.status === 'updated', `${name} was ${agent.status}: ${JSON.stringify(agent)}`);
  }
  const roots = readFileSync(join(codexHome, 'config.toml'), 'utf8');
  check(roots.includes('writable_roots'), `the Codex config has no writable root: ${roots}`);
  const settings = JSON.parse(readFileSync(join(claudeHome, 'settings.json'), 'utf8'));
  check(settings.permissions?.additionalDirectories?.[0] === report.dataDir, `Claude Code got ${JSON.stringify(settings)}`);
  const again = JSON.parse(await agboard(['--json', 'setup', '--agent', 'all', '--yes'], environment(systemPath)));
  check(again.agents.every((agent) => agent.status === 'unchanged'), `a second setup changed ${JSON.stringify(again)}`);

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
