// A fake `codex`. It answers the plugin commands that `agboard setup` and `agboard update` run (plugin.mjs). Started
// as `codex ... app-server --listen stdio://`, it answers the JSON-RPC requests that setup makes to trust the plugin's
// hooks.
import { hookRequest, pluginCommand } from './plugin.mjs';
import { emit, exitAfterFlush, readLines } from './util.mjs';

function receive(line) {
  let message;
  try {
    message = JSON.parse(line);
  } catch {
    return;
  }
  const { method, id } = message;
  if (method === undefined) return;
  const hook = hookRequest('codex', message);
  if (hook) {
    if (hook.before) emit(hook.before);
    emit(hook.reply);
    return;
  }
  if (method === 'initialize') {
    emit({ id, result: { userAgent: 'fake-codex' } });
    return;
  }
  if (id !== undefined) emit({ id, error: { code: -32601, message: `fake codex: unexpected method ${method}` } });
}

const args = process.argv.slice(2);
if (args.includes('app-server')) {
  readLines(process.stdin, receive, () => exitAfterFlush(0));
} else {
  pluginCommand('codex', args);
}
