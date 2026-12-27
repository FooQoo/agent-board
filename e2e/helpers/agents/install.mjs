// Puts the fake agent CLIs on a folder of their own and gives specs and capture scripts a handle on them.
//
//   const fake = installFakeAgents(dir, { version });                  // dir/bin has `claude` and `codex`
//   spawnSync(binary, ['setup'], { env: { ...process.env, ...fake.env } });   // setup finds them first on PATH
//
// The fakes answer only the plugin commands that `agboard setup` and `agboard update` run. Nothing here changes the
// PATH of the process that calls it: `fake.env` is for the child that needs the fakes.
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));

const quote = (text) => `'${String(text).replaceAll("'", "'\\''")}'`;

const readLines = (file) => (existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter((line) => line.trim() !== '') : []);

/**
 * Installs the fake CLIs below `dir` and returns their handle. `version` is the version the fake plugin commands
 * report as installed (`agboard setup` compares it).
 */
export function installFakeAgents(dir, { version = '0.0.0' } = {}) {
  const bin = path.join(dir, 'bin');
  const state = path.join(dir, 'fake-state');
  mkdirSync(bin, { recursive: true });
  mkdirSync(state, { recursive: true });
  for (const [name, entry] of Object.entries({ claude: 'fake-claude.mjs', codex: 'fake-codex.mjs' })) {
    const file = path.join(bin, name);
    writeFileSync(
      file,
      [
        '#!/bin/sh',
        `export AGBOARD_FAKE_STATE=${quote(state)}`,
        `export AGBOARD_FAKE_VERSION=${quote(version)}`,
        `exec ${quote(process.execPath)} ${quote(path.join(here, entry))} "$@"`,
        '',
      ].join('\n'),
    );
    chmodSync(file, 0o755);
  }
  return {
    /** The folder with the commands; put it first on the PATH of the process that starts them. */
    bin,
    /** The state folder: what is "installed" and what the CLIs logged. */
    state,
    /** Environment for the child that needs the fakes: its PATH with `bin` first. Merge it over the child's own. */
    env: { PATH: `${bin}${path.delimiter}${process.env.PATH ?? ''}` },
    /** The plugin commands a fake `claude` or `codex` was given, one line each. */
    pluginLog: (agent) => readLines(path.join(state, `${agent}.log`)),
  };
}
