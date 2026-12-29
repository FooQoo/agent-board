#!/usr/bin/env node
// Checks the plugin's launcher on this machine against a release on disk, built here from a
// built `agboard`, as the latest GitHub Release would hold it: a hook before the download does
// nothing, the first command learns the version from SHA256SUMS, downloads the archive, checks
// it, and runs it, a new session a day later moves to a newer release, and an archive that does
// not match its checksum is refused. On Windows it checks both the sh launcher (Git Bash) and agboard.ps1
// (Windows PowerShell). The programs folder is in a temporary folder whose path has spaces and
// Japanese.
//
// Usage: node scripts/ci/launcher-smoke.mjs <path to agboard>

import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

if (!process.argv[2]) {
  console.error('Usage: node scripts/ci/launcher-smoke.mjs <path to agboard>');
  process.exit(2);
}
const binary = resolve(process.argv[2]);
const windows = process.platform === 'win32';
const scripts = join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'plugins', 'agboard', 'scripts');
const version = execFileSync(binary, ['--version'], { encoding: 'utf8' }).trim().split(/\s+/).pop();

const root = mkdtempSync(join(tmpdir(), 'agboard launcher '));
const stage = join(root, 'stage');
mkdirSync(stage);

function check(condition, message) {
  if (!condition) throw new Error(message);
}

function step(text) {
  console.log(`- ${text}`);
}

/** A release folder of `label` whose SHA256SUMS lists every archive, wrong when `tamper`. */
function release(name, tamper, label = version) {
  const folder = join(root, name);
  mkdirSync(folder);
  const program = windows ? 'agboard.exe' : 'agboard';
  copyFileSync(binary, join(stage, program));
  const archives = windows
    ? [`agboard-${label}-x86_64-pc-windows-msvc.zip`]
    : ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu'].map(
        (t) => `agboard-${label}-${t}.tar.gz`,
      );
  let sums = '';
  for (const archive of archives) {
    const out = join(folder, archive);
    if (windows) {
      // Windows tar writes a ZIP file for a name that ends in .zip.
      execFileSync(join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe'), ['-a', '-cf', out, '-C', stage, program]);
    } else {
      execFileSync('tar', ['-czf', out, '-C', stage, program]);
    }
    let sum = createHash('sha256').update(readFileSync(out)).digest('hex');
    if (tamper) sum = `${sum[0] === '0' ? '1' : '0'}${sum.slice(1)}`;
    sums += `${sum}  ${archive}\n`;
  }
  writeFileSync(join(folder, 'SHA256SUMS'), sums);
  return folder;
}

/** Runs a launcher with a fresh programs folder. */
function launch(kind, folder, programs, args) {
  const env = {
    ...process.env,
    AGBOARD_RELEASE_URL: pathToFileURL(folder).href,
    AGBOARD_HOME: join(root, 'board'),
    AGBOARD_AUTOSTART: '0',
    // A session of Codex writes its rule here, never into the real Codex folder.
    CODEX_HOME: join(programs, 'codex'),
    XDG_DATA_HOME: programs,
    LOCALAPPDATA: programs,
  };
  delete env.AGBOARD_BIN;
  const start = args[0] === 'session-start';
  const [command, prefix] =
    kind === 'ps1'
      ? ['powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(scripts, 'agboard.ps1')]]
      : ['sh', [join(scripts, start ? 'session-start' : 'agboard')]];
  if (start && kind !== 'ps1') args = args.slice(1);
  const result = spawnSync(command, [...prefix, ...args], { env, input: '{}', encoding: 'utf8' });
  return { code: result.status, out: result.stdout.trim(), err: result.stderr.trim() };
}

/** The folder a launcher keeps the program of `label` in, under `programs`. */
const installed = (programs, label = version) =>
  join(programs, 'agboard', 'bin', label, windows ? 'agboard.exe' : 'agboard');
/** The version the launcher runs, as it wrote it under `programs`. */
const current = (programs) => readFileSync(join(programs, 'agboard', 'version'), 'utf8').trim();
const newer = '99.0.0';

try {
  const good = release('release', false);
  const bad = release('tampered', true);
  const next = release('newer', false, newer);
  for (const kind of windows ? ['sh', 'ps1'] : ['sh']) {
    const programs = join(root, `プログラム ${kind}`);
    step(`${kind}: a hook before the download does nothing`);
    const hook = launch(kind, good, programs, ['hook', '--agent', 'claude']);
    check(hook.code === 0 && hook.out === '', `the hook gave ${JSON.stringify(hook)}`);
    check(!existsSync(installed(programs)), 'the hook downloaded the program');

    step(`${kind}: the first command downloads, checks, and runs the program`);
    const first = launch(kind, good, programs, ['--version']);
    check(first.code === 0 && first.out === `agboard ${version}`, `--version gave ${JSON.stringify(first)}`);
    check(existsSync(installed(programs)), `no program in ${basename(programs)}`);
    check(current(programs) === version, `the launcher runs ${current(programs)}`);

    step(`${kind}: a new session a day later moves to a newer release`);
    const day = new Date(Date.now() - 2 * 24 * 3600 * 1000);
    utimesSync(join(programs, 'agboard', 'version'), day, day);
    const session = launch(kind, next, programs, ['session-start', 'codex']);
    check(session.code === 0, `session-start gave ${JSON.stringify(session)}`);
    check(existsSync(installed(programs, newer)), `no program of ${newer}`);
    check(current(programs) === newer, `the launcher runs ${current(programs)} after the check`);
    if (kind === 'sh') {
      step('sh: the session wrote the stable path and the Codex rule, and the path runs the program');
      const shim = join(programs, 'agboard', 'agboard');
      const rule = readFileSync(join(programs, 'codex', 'rules', 'agboard.rules'), 'utf8');
      check(rule.includes('prefix_rule(pattern=["sh", ['), `the rule says ${rule}`);
      const viaShim = spawnSync('sh', [shim, '--version'], {
        env: { ...process.env, XDG_DATA_HOME: programs, LOCALAPPDATA: programs, AGBOARD_BIN: '' },
        encoding: 'utf8',
      });
      check(viaShim.stdout.trim() === `agboard ${version}`, `the stable path gave ${JSON.stringify(viaShim)}`);
    }

    step(`${kind}: an archive that does not match its checksum is refused`);
    const refused = join(root, `拒否 ${kind}`);
    const wrong = launch(kind, bad, refused, ['--version']);
    check(wrong.code === 1, `a wrong checksum gave ${JSON.stringify(wrong)}`);
    check(wrong.err.includes('does not match its checksum'), `the refusal says ${wrong.err}`);
    check(!existsSync(installed(refused)), 'the program of a wrong checksum was kept');
  }
  console.log('The launcher smoke test passed.');
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
