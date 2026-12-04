// The fake of a person's own chat session (`claude chat --var name=value ...`): not a session the board started, but
// a process named after the tool that works the board with the `agboard` commands, as an orchestrator chat does. The
// script plays without any protocol output: only `run`, `wait` (`{"file": ...}`), `mark`, `stop` and `crash` mean
// something here. Its commands' results are kept for the spec with `"save"` (see engine.mjs).
import { runScript } from './engine.mjs';
import { exitAfterFlush } from './util.mjs';

/** Parses `--var name=value` pairs of the command line. */
function varsOf(args) {
  const vars = {};
  for (let at = 0; at < args.length; at += 1) {
    if (args[at] !== '--var') continue;
    const [name, ...value] = (args[at + 1] ?? '').split('=');
    vars[name] = value.join('=');
  }
  return vars;
}

export function runChat(agent, args) {
  let started = false;
  const quiet = () => {};
  const io = {
    turnOpen: false,
    session: 'chat',
    onInterrupt: quiet,
    // The script starts at once; a chat has no board message to wait for.
    nextMessage: () => (started ? new Promise(() => {}) : ((started = true), Promise.resolve(''))),
    say: quiet,
    toolCall: quiet,
    toolResult: quiet,
    permission: async () => true,
    end: quiet,
    fail: quiet,
    limit: quiet,
    stop: () => {
      exitAfterFlush(0);
      return new Promise(() => {});
    },
    crash: ({ code, stderr }) => {
      exitAfterFlush(code, stderr);
      return new Promise(() => {});
    },
  };
  runScript(io, { agent, resumed: false, vars: varsOf(args), chat: true })
    .then(() => exitAfterFlush(0))
    .catch((error) => exitAfterFlush(70, `fake ${agent} chat: ${error.message}`));
}
