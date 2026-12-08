// Puts the fake agent CLIs on a folder of their own and gives specs and capture scripts a handle on them.
//
//   const fake = installFakeAgents(dir, { binary });      // dir/bin has `claude`, `codex` and `fake-provider`
//   spawn(binary, ['serve'], { env: { ...process.env, ...fake.env } });   // the serve finds them first on PATH
//   fake.useScript('chat-plain');                          // the script the next launches play
//
// Nothing here changes the PATH of the process that calls it: `fake.env` is for the child that needs the fakes.
import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..', '..', '..');

/** The folder of the scripts, `e2e/fixtures/runs`. */
export const scriptsDir = path.resolve(here, '..', '..', 'fixtures', 'runs');

const windows = process.platform === 'win32';
const exe = windows ? '.exe' : '';

/** Compiles `shim.rs` (the program a Windows command is a copy of) into `dir`, once. */
function buildShim(dir) {
  const out = path.join(dir, 'shim.exe');
  if (!existsSync(out)) execFileSync('rustc', ['--edition', '2021', '-O', path.join(here, 'shim.rs'), '-o', out], { stdio: 'inherit' });
  return out;
}

const quote = (text) => `'${String(text).replaceAll("'", "'\\''")}'`;

const readLines = (file) => (existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter((line) => line.trim() !== '') : []);

/**
 * Installs the fake CLIs below `dir` and returns their handle.
 * - `binary`: the `agboard` that script steps run (default `AGBOARD_E2E_BINARY`, else the debug build);
 * - `version`: the version the fake plugin commands report as installed (`agboard setup` compares it).
 */
export function installFakeAgents(dir, { binary, version = '0.0.0' } = {}) {
  const agboard = binary ?? process.env.AGBOARD_E2E_BINARY ?? path.join(repoRoot, 'target', 'debug', 'agboard');
  const bin = path.join(dir, 'bin');
  const state = path.join(dir, 'fake-state');
  const tools = path.join(state, 'tools');
  mkdirSync(bin, { recursive: true });
  mkdirSync(tools, { recursive: true });
  const link = path.join(tools, `agboard${exe}`);
  rmSync(link, { force: true });
  try {
    symlinkSync(agboard, link);
  } catch {
    // Windows lets only a privileged user make a symlink.
    copyFileSync(agboard, link);
  }
  const commands = { claude: 'fake-claude.mjs', codex: 'fake-codex.mjs', 'fake-provider': 'fake-provider.mjs' };
  for (const [name, entry] of Object.entries(commands)) {
    const file = path.join(bin, `${name}${exe}`);
    if (windows) {
      copyFileSync(buildShim(dir), file);
      writeFileSync(
        path.join(bin, `${name}.shim`),
        [process.execPath, path.join(here, entry), `AGBOARD_FAKE_STATE=${state}`, `AGBOARD_FAKE_SCRIPTS=${scriptsDir}`, `AGBOARD_FAKE_VERSION=${version}`, ''].join('\n'),
      );
      continue;
    }
    writeFileSync(
      file,
      [
        '#!/bin/sh',
        `export AGBOARD_FAKE_STATE=${quote(state)}`,
        `export AGBOARD_FAKE_SCRIPTS=${quote(scriptsDir)}`,
        `export AGBOARD_FAKE_VERSION=${quote(version)}`,
        // A chat (`<command> chat ...`) is not exec'd: the shell stays above it, so the chat shows as `sh <command>`, as a
        // person's own `claude` session does to the board's orchestrator detection.
        `if [ "$1" = chat ]; then ${quote(process.execPath)} ${quote(path.join(here, entry))} "$@"; exit $?; fi`,
        `exec ${quote(process.execPath)} ${quote(path.join(here, entry))} "$@"`,
        '',
      ].join('\n'),
    );
    chmodSync(file, 0o755);
  }

  const marks = path.join(state, 'marks');
  const signals = path.join(state, 'signals');
  const parse = (file, agent) =>
    readLines(file)
      .map((line) => JSON.parse(line))
      .filter((entry) => agent === undefined || entry.agent === agent);

  return {
    /** The folder with the commands; put it first on the PATH of the process that starts them. */
    bin,
    /** The state folder: script choice, signals, marks, and what the CLIs logged. */
    state,
    /** Environment for the child that needs the fakes: its PATH with `bin` first. Merge it over the child's own. */
    env: { PATH: `${bin}${path.delimiter}${process.env.PATH ?? ''}` },
    /** The command to register as an external provider: `agboard provider add -- <this>`. */
    providerCommand: path.join(bin, `fake-provider${exe}`),
    /** Chooses the script the next launches play: a file name in `e2e/fixtures/runs` (without `.json`) or a path. */
    useScript(name, agent) {
      writeFileSync(path.join(state, agent ? `script.${agent}` : 'script'), name);
    },
    /** Lets a script that waits for `{"wait": {"file": name}}` go on. */
    signal(name) {
      mkdirSync(signals, { recursive: true });
      writeFileSync(path.join(signals, name), '');
    },
    /** Whether a script has reached `{"mark": name}`. */
    hasMark: (name) => existsSync(path.join(marks, name)),
    /** The process id a `{"spawn": name}` step recorded as `<name>-child` or `<name>-orphan`, or undefined until it ran. */
    pid(name) {
      const file = path.join(state, 'pids', name);
      return existsSync(file) ? Number(readFileSync(file, 'utf8')) : undefined;
    },
    /** What a script step saved with `"save": name`: `{code, stdout, stderr}`, or undefined until it ran. */
    output(name) {
      const file = path.join(state, 'outputs', `${name}.json`);
      return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : undefined;
    },
    /** What the CLIs were started with, oldest first: `{agent, args, cwd, resumed, session}`. */
    launches: (agent) => parse(path.join(state, 'launches.jsonl'), agent),
    /** The first prompts and notes the scripts took, oldest first: `{agent, text}`. */
    messages: (agent) => parse(path.join(state, 'messages.jsonl'), agent),
    /** The plugin commands a fake `claude` or `codex` was given, one line each. */
    pluginLog: (agent) => readLines(path.join(state, `${agent}.log`)),
    /** Forgets the script choice, the signals and marks, and the logs, so the next test starts clean. */
    reset() {
      for (const name of ['script', 'script.claude', 'script.codex', 'script.provider', 'launches.jsonl', 'messages.jsonl']) {
        rmSync(path.join(state, name), { force: true });
      }
      rmSync(marks, { recursive: true, force: true });
      rmSync(signals, { recursive: true, force: true });
      rmSync(path.join(state, 'outputs'), { recursive: true, force: true });
      rmSync(path.join(state, 'pids'), { recursive: true, force: true });
    },
  };
}
