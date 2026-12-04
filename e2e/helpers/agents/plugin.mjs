// The plugin commands of the fake `codex` and `claude`, which `agboard setup` runs, the same script as the fakes of
// `tests/support/fake_agents.rs`. Each command is logged to `<agent>.log` of the state folder, and what is
// "installed" is kept in files there. Everything a command prints is what the real CLI prints in these cases.
import fs from 'node:fs';
import path from 'node:path';
import { exitAfterFlush, stateDir } from './util.mjs';

const version = () => process.env.AGBOARD_FAKE_VERSION ?? '0.0.0';

function files(agent) {
  const state = stateDir();
  const file = (suffix) => path.join(state, `${agent}.${suffix}`);
  return {
    log: file('log'),
    fail: file('fail'),
    installed: file('installed'),
    market: file('market'),
    trusted: file('trusted'),
    trustWrites: path.join(state, 'trust-writes.log'),
  };
}

const read = (file) => fs.readFileSync(file, 'utf8');
const exists = (file) => fs.existsSync(file);
const remove = (file) => fs.rmSync(file, { force: true });

/** Answers one plugin command and ends the process. */
export function pluginCommand(agent, args) {
  const f = files(agent);
  const line = args.join(' ');
  fs.appendFileSync(f.log, `${line}\n`);
  const print = (text) => process.stdout.write(`${text}\n`);
  const fail = (text) => exitAfterFlush(1, text);

  if (exists(f.fail) && line.startsWith(read(f.fail))) return fail('fake failure: network is unreachable');

  if (line === 'plugin list --json') {
    if (exists(f.installed)) {
      const installed = read(f.installed);
      print(
        agent === 'codex'
          ? JSON.stringify({ installed: [{ pluginId: 'agboard@agboard', version: installed, enabled: true }], available: [] })
          : JSON.stringify([{ id: 'agboard@agboard', version: installed, scope: 'user', enabled: true }]),
      );
    } else {
      print(agent === 'codex' ? '{"installed":[],"available":[]}' : '[]');
    }
    return exitAfterFlush(0);
  }
  if (line.startsWith('plugin marketplace add ')) {
    const source = line.slice('plugin marketplace add '.length);
    if (exists(f.market) && read(f.market) !== source) {
      if (agent === 'codex') {
        return fail("Error: marketplace 'agboard' is already added from a different source; remove it before adding this source");
      }
      print('{"outcome":"failed","failureCode":"declared","error":"source does not match"}');
      return exitAfterFlush(1);
    }
    fs.writeFileSync(f.market, source);
    print('{"outcome":"ok"}');
    return exitAfterFlush(0);
  }
  if (line === 'plugin marketplace remove agboard --json') {
    remove(f.market);
    remove(f.installed);
    print('{}');
    return exitAfterFlush(0);
  }
  if (line === 'plugin add agboard@agboard --json' || line === 'plugin install agboard@agboard --json') {
    if (!exists(f.market)) return fail('no marketplace');
    fs.writeFileSync(f.installed, version());
    remove(f.trusted);
    print('{}');
    return exitAfterFlush(0);
  }
  if (line === 'plugin update agboard@agboard --json') {
    print('{}');
    return exitAfterFlush(0);
  }
  return fail(`fake: unexpected arguments: ${line}`);
}

/** The `codex app-server` requests setup makes; `request` is a parsed line, and the return value is the reply or null. */
export function hookRequest(agent, request) {
  const f = files(agent);
  switch (request.method) {
    case 'hooks/list': {
      const status = exists(f.trusted) ? 'trusted' : 'untrusted';
      const hook = (key, hash, trustStatus, pluginId) => ({ key, currentHash: hash, trustStatus, pluginId });
      return {
        before: { method: 'note', params: {} },
        reply: {
          id: request.id,
          result: {
            data: [
              {
                cwd: 'x',
                hooks: [
                  hook('agboard@agboard:hooks/codex.json:session_start:0:0', 'sha256:aaa', status, 'agboard@agboard'),
                  hook('agboard@agboard:hooks/codex.json:post_tool_use:0:0', 'sha256:bbb', status, 'agboard@agboard'),
                  hook('other@elsewhere:hooks.json:stop:0:0', 'sha256:ccc', 'untrusted', 'other@elsewhere'),
                ],
              },
            ],
          },
        },
      };
    }
    case 'config/value/write':
      fs.appendFileSync(f.trustWrites, `${JSON.stringify(request)}\n`);
      fs.writeFileSync(f.trusted, '');
      return { reply: { id: request.id, result: { status: 'ok' } } };
    default:
      return null;
  }
}
