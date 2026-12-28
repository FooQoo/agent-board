#!/usr/bin/env node
// Fail unless the candidates of one release run are the complete, matching set.
//
// Usage: check-candidates.mjs --candidates DIR --version X.Y.Z --sha SHA --run-id ID
//                             [--target TARGET ...] [--out DIR]
//
// DIR holds one candidate-<target> directory per target, as downloaded from the workflow
// artifacts. Without --target the set must be exactly the five release targets (both macOS
// CPUs, Linux x86_64 and AArch64, and Windows x86_64); with --target, only those. For every target the
// directory must hold exactly:
//
//   * agboard-<version>-<target>.tar.gz (.zip for Windows), a readable archive whose members
//     are exactly the binary, LICENSE and THIRD_PARTY_NOTICES.txt;
//   * candidate.json whose version, target, sha, run_id and signed:false equal the expected
//     values, so every asset comes from the same version, commit and workflow run.
//
// A missing or extra directory, a missing or extra file, an unreadable archive or any
// differing record fails the check; every problem is listed and nothing is copied. On
// success, --out receives the archives (and nothing else).

import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';
import zlib from 'node:zlib';

const TARGETS = [
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'x86_64-unknown-linux-gnu',
  'aarch64-unknown-linux-gnu',
  'x86_64-pc-windows-msvc',
];
const NOTICES = ['LICENSE', 'THIRD_PARTY_NOTICES.txt'];

const isWindows = (target) => target.endsWith('-windows-msvc');
const archiveName = (version, target) =>
  `agboard-${version}-${target}.${isWindows(target) ? 'zip' : 'tar.gz'}`;

/** The member names of a gzipped tar archive; pax and GNU long-name records are followed. */
function tarMembers(bytes) {
  const data = zlib.gunzipSync(bytes);
  const names = new Set();
  let offset = 0;
  let longName = null;
  let paxPath = null;
  const field = (start, length) => {
    const raw = data.subarray(offset + start, offset + start + length);
    const end = raw.indexOf(0);
    return raw.subarray(0, end === -1 ? raw.length : end).toString('utf8');
  };
  while (offset + 512 <= data.length) {
    if (data.subarray(offset, offset + 512).every((byte) => byte === 0)) break;
    const size = parseInt(field(124, 12).trim() || '0', 8);
    if (Number.isNaN(size)) throw new Error('bad tar header');
    const type = field(156, 1);
    const body = data.subarray(offset + 512, offset + 512 + size);
    if (body.length !== size) throw new Error('truncated tar');
    if (type === 'L') {
      longName = body.toString('utf8').replace(/\0+$/, '');
    } else if (type === 'x') {
      const match = /(?:^|\n)\d+ path=([^\n]*)\n/.exec(body.toString('utf8'));
      paxPath = match ? match[1] : null;
    } else if (type !== 'g') {
      const prefix = field(345, 155);
      let name = longName ?? paxPath ?? (prefix ? `${prefix}/${field(0, 100)}` : field(0, 100));
      name = name.replace(/^\.\//, '');
      if (name && name !== '.') names.add(name);
      longName = null;
      paxPath = null;
    }
    offset += 512 + Math.ceil(size / 512) * 512;
  }
  return names;
}

/** The member names of a ZIP archive, read from its central directory. */
function zipMembers(bytes) {
  let end = -1;
  for (let i = bytes.length - 22; i >= Math.max(0, bytes.length - 22 - 65535); i -= 1) {
    if (bytes.readUInt32LE(i) === 0x06054b50) {
      end = i;
      break;
    }
  }
  if (end < 0) throw new Error('no end of central directory');
  const count = bytes.readUInt16LE(end + 10);
  let offset = bytes.readUInt32LE(end + 16);
  const names = new Set();
  for (let n = 0; n < count; n += 1) {
    if (bytes.readUInt32LE(offset) !== 0x02014b50) throw new Error('bad central directory');
    const nameLength = bytes.readUInt16LE(offset + 28);
    const extraLength = bytes.readUInt16LE(offset + 30);
    const commentLength = bytes.readUInt16LE(offset + 32);
    names.add(bytes.subarray(offset + 46, offset + 46 + nameLength).toString('utf8'));
    offset += 46 + nameLength + extraLength + commentLength;
  }
  return names;
}

function members(file) {
  const bytes = fs.readFileSync(file);
  return file.endsWith('.zip') ? zipMembers(bytes) : tarMembers(bytes);
}

const sorted = (set) => JSON.stringify([...set].sort());

function checkTarget(root, target, want, problems) {
  const directory = path.join(root, `candidate-${target}`);
  const name = archiveName(want.version, target);
  if (!fs.statSync(directory, { throwIfNoEntry: false })?.isDirectory()) {
    problems.push(`${target}: no candidate (the build did not finish or was not uploaded)`);
    return null;
  }
  const found = new Set(fs.readdirSync(directory));
  const expected = new Set([name, 'candidate.json']);
  const missing = [...expected].filter((entry) => !found.has(entry));
  const unexpected = [...found].filter((entry) => !expected.has(entry));
  if (missing.length || unexpected.length) {
    problems.push(
      `${target}: files differ: missing ${sorted(missing)}, unexpected ${sorted(unexpected)}`,
    );
  }
  const recordPath = path.join(directory, 'candidate.json');
  if (fs.statSync(recordPath, { throwIfNoEntry: false })?.isFile()) {
    let record;
    try {
      record = JSON.parse(fs.readFileSync(recordPath, 'utf8'));
    } catch {
      problems.push(`${target}: candidate.json is unreadable`);
    }
    if (record !== undefined) {
      if (record && typeof record === 'object' && !Array.isArray(record)) {
        const full = { ...want, target, signed: false };
        for (const [key, value] of Object.entries(full)) {
          if (record[key] !== value) {
            problems.push(
              `${target}: candidate.json ${key} is ${JSON.stringify(record[key])}, expected ${JSON.stringify(value)}`,
            );
          }
        }
      } else {
        problems.push(`${target}: candidate.json is not an object`);
      }
    }
  }
  const archive = path.join(directory, name);
  if (!fs.statSync(archive, { throwIfNoEntry: false })?.isFile()) return null;
  const binary = isWindows(target) ? 'agboard.exe' : 'agboard';
  let names;
  try {
    names = members(archive);
  } catch {
    problems.push(`${target}: ${name} cannot be read`);
    return null;
  }
  const wanted = new Set([binary, ...NOTICES]);
  if (sorted(names) !== sorted(wanted)) {
    problems.push(`${target}: ${name} holds ${sorted(names)}, expected ${sorted(wanted)}`);
  }
  return archive;
}

function main() {
  const { values } = parseArgs({
    options: {
      candidates: { type: 'string' },
      version: { type: 'string' },
      sha: { type: 'string' },
      'run-id': { type: 'string' },
      target: { type: 'string', multiple: true },
      out: { type: 'string' },
    },
  });
  for (const required of ['candidates', 'version', 'sha', 'run-id']) {
    if (!values[required]) {
      console.error(`check-candidates: --${required} is required`);
      return 2;
    }
  }
  for (const target of values.target ?? []) {
    if (!TARGETS.includes(target)) {
      console.error(`check-candidates: unknown target ${target}`);
      return 2;
    }
  }
  const root = values.candidates;
  const targets = values.target?.length ? values.target : TARGETS;
  const problems = [];
  const present = fs.statSync(root, { throwIfNoEntry: false })?.isDirectory()
    ? fs.readdirSync(root)
    : [];
  const allowed = new Set(targets.map((target) => `candidate-${target}`));
  for (const extra of present.filter((entry) => !allowed.has(entry)).sort()) {
    problems.push(`unexpected entry in the candidate set: ${extra}`);
  }
  const want = { version: values.version, sha: values.sha, run_id: String(values['run-id']) };
  const archives = targets
    .map((target) => checkTarget(root, target, want, problems))
    .filter(Boolean);
  if (problems.length || archives.length !== targets.length) {
    for (const problem of problems) console.error(`check-candidates: ${problem}`);
    console.error('check-candidates: FAILED, the release must not be published');
    return 1;
  }
  if (values.out) {
    fs.mkdirSync(values.out, { recursive: true });
    for (const archive of archives) {
      fs.copyFileSync(archive, path.join(values.out, path.basename(archive)));
    }
  }
  console.log(
    `check-candidates: ${targets.length} targets of ${values.version} from ${values.sha.slice(0, 12)} run ${values['run-id']}: ok`,
  );
  return 0;
}

process.exitCode = main();
