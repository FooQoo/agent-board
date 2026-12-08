#!/usr/bin/env node
// A stand-in for the `claude` and `codex` commands that `agboard setup` and `agboard update`
// run, for scripts/ci/setup-hook-smoke.mjs. It answers the plugin commands from files in the
// state folder (FAKE_AGENT_STATE) and records every call in <agent>.log there; `codex
// app-server` answers the hook list and records the trust it is given. It never reaches a real
// agent or the network.
//
// Usage: node fake-agent.mjs <claude|codex> <arguments...>

import { appendFileSync, existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';

const [agent, ...rest] = process.argv.slice(2);
const state = process.env.FAKE_AGENT_STATE;
const version = process.env.FAKE_AGENT_VERSION;
const file = (suffix) => join(state, `${agent}.${suffix}`);
const read = (suffix) => (existsSync(file(suffix)) ? readFileSync(file(suffix), 'utf8') : null);
const call = rest.join(' ');
appendFileSync(file('log'), `${call}\n`);

function list() {
  const installed = read('installed');
  if (agent === 'claude') {
    return installed ? [{ id: 'agboard@agboard', version: installed, scope: 'user', enabled: true }] : [];
  }
  const plugins = installed
    ? [{ pluginId: 'agboard@agboard', name: 'agboard', marketplaceName: 'agboard', version: installed, installed: true, enabled: true }]
    : [];
  return { installed: plugins, available: [] };
}

function hooks() {
  const trust = existsSync(file('trusted')) ? 'trusted' : 'untrusted';
  const hook = (event, hash) => ({
    key: `agboard@agboard:hooks/codex.json:${event}:0:0`,
    currentHash: `sha256:${hash}`,
    trustStatus: trust,
    pluginId: 'agboard@agboard',
  });
  return { data: [{ cwd: 'x', hooks: [hook('session_start', 'aaa'), hook('post_tool_use', 'bbb')] }] };
}

if (call === 'plugin list --json') {
  console.log(JSON.stringify(list()));
} else if (call.startsWith('plugin marketplace add ')) {
  writeFileSync(file('market'), call.slice('plugin marketplace add '.length));
  console.log('{"outcome":"ok"}');
} else if (call === 'plugin marketplace remove agboard --json') {
  rmSync(file('market'), { force: true });
  rmSync(file('installed'), { force: true });
  console.log('{}');
} else if (call === 'plugin add agboard@agboard --json' || call === 'plugin install agboard@agboard --json') {
  if (!existsSync(file('market'))) {
    console.error('no marketplace');
    process.exit(1);
  }
  writeFileSync(file('installed'), version);
  rmSync(file('trusted'), { force: true });
  console.log('{}');
} else if (call === 'plugin update agboard@agboard --json') {
  console.log('{}');
} else if (call === 'app-server') {
  for await (const line of createInterface({ input: process.stdin })) {
    const request = JSON.parse(line);
    if (request.method === 'initialize') {
      console.log(JSON.stringify({ id: request.id, result: { userAgent: 'fake' } }));
    } else if (request.method === 'hooks/list') {
      console.log(JSON.stringify({ id: request.id, result: hooks() }));
    } else if (request.method === 'config/value/write') {
      appendFileSync(join(state, 'trust-writes.log'), `${line}\n`);
      writeFileSync(file('trusted'), '');
      console.log(JSON.stringify({ id: request.id, result: { status: 'ok' } }));
    }
  }
} else {
  console.error(`fake: unexpected arguments: ${call}`);
  process.exit(1);
}
