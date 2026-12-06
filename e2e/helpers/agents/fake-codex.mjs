// A fake `codex`. Started as `codex ... app-server --listen stdio://` it speaks the JSON-RPC of the Codex app-server,
// in the shapes of src/system/providers/acp_agent/codex/items.rs, and plays a script (see engine.mjs). A tool call is a
// command item: a `Bash` tool runs its `command`, a `Read` tool shows as `cat <file>`, any other tool as its name and
// input. Started with the plugin commands that `agboard setup` runs, it answers those (plugin.mjs).
import { runScript } from './engine.mjs';
import { hookRequest, pluginCommand } from './plugin.mjs';
import { AbortedError, Mailbox, emit, exitAfterFlush, readLines, recordLaunch } from './util.mjs';

class CodexIo {
  constructor(args) {
    this.args = args;
    this.resumed = false;
    this.session = 'fake-thread';
    this.thread = this.session;
    this.mailbox = new Mailbox();
    this.turnOpen = false;
    this.turnId = null;
    this.turnCount = 0;
    this.itemCount = 0;
    this.approvals = new Map();
    this.approvalCount = 0;
    this.items = new Map();
    this.silent = new Set();
    this.interruptHandlers = [];
  }

  notify(method, params) {
    emit({ method, params });
  }

  receive(line) {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      return;
    }
    const { method, id } = message;
    if (method === undefined) {
      const pending = this.approvals.get(id);
      if (pending) pending(message.result?.decision);
      return;
    }
    const hook = hookRequest('codex', message);
    if (hook) {
      if (hook.before) emit(hook.before);
      emit(hook.reply);
      return;
    }
    switch (method) {
      case 'initialize':
        emit({ id, result: { userAgent: 'fake-codex' } });
        break;
      case 'thread/start':
      case 'thread/resume':
        this.resumed = method === 'thread/resume';
        this.thread = message.params?.threadId ?? this.session;
        this.session = this.thread;
        recordLaunch('codex', { args: this.args, cwd: process.cwd(), resumed: this.resumed, session: this.session });
        emit({ id, result: { thread: { id: this.thread } } });
        break;
      case 'turn/start': {
        this.turnCount += 1;
        this.turnId = `fake-turn-${this.turnCount}`;
        emit({ id, result: { turn: { id: this.turnId, status: 'inProgress' } } });
        if (!this.turnOpen) {
          this.turnOpen = true;
          this.notify('turn/started', { threadId: this.thread, turn: { id: this.turnId, status: 'inProgress' } });
        }
        this.mailbox.push(textOf(message.params?.input));
        break;
      }
      case 'turn/steer':
        if (this.turnOpen) {
          emit({ id, result: { turnId: this.turnId } });
          this.mailbox.push(textOf(message.params?.input));
        } else {
          emit({ id, error: { code: -32600, message: 'no active turn to steer' } });
        }
        break;
      case 'turn/interrupt':
        emit({ id, result: {} });
        if (this.turnOpen) {
          this.interruptHandlers.forEach((handler) => handler());
          this.complete('interrupted', null);
        }
        break;
      default:
        // A notification (such as `initialized`) has no id and gets no reply.
        if (id !== undefined) emit({ id, error: { code: -32601, message: `fake codex does not handle ${method}` } });
    }
  }

  onInterrupt(handler) {
    this.interruptHandlers.push(handler);
  }

  nextMessage(signal) {
    return this.mailbox.next(signal);
  }

  complete(status, error) {
    this.turnOpen = false;
    this.notify('turn/completed', {
      threadId: this.thread,
      turn: { id: this.turnId, rootTurnId: this.turnId, items: [], status, error },
    });
  }

  /** Where an event goes: the session's own thread, or, for a subagent's work, a thread of its own. */
  place(parent) {
    if (!parent) return { threadId: this.thread, turnId: this.turnId };
    return { threadId: `${this.thread}-${parent}`, turnId: `${this.turnId}-${parent}` };
  }

  say(text, parent) {
    this.itemCount += 1;
    const item = { type: 'agentMessage', id: `fake-message-${this.itemCount}`, text: '' };
    const at = this.place(parent);
    this.notify('item/started', { ...at, item });
    this.notify('item/agentMessage/delta', { ...at, itemId: item.id, delta: text });
    this.notify('item/completed', { ...at, item: { ...item, text } });
  }

  commandOf(name, input) {
    if (name === 'Bash') return input.command ?? '';
    if (name === 'Read') return `cat ${input.file_path ?? ''}`;
    return `${name} ${JSON.stringify(input)}`;
  }

  toolCall({ id, name, input, parent }) {
    const command = `/bin/sh -lc '${this.commandOf(name, input)}'`;
    const item = { type: 'commandExecution', id, command, cwd: process.cwd(), status: 'inProgress', aggregatedOutput: null, exitCode: null };
    this.items.set(id, item);
    // A subagent has no item of its own; its work is on a thread of its own.
    if (name === 'Agent') return void this.silent.add(id);
    this.notify('item/started', { ...this.place(parent), item });
  }

  toolResult({ id, output, isError, parent }) {
    const item = this.items.get(id);
    if (!item || this.silent.has(id)) return;
    this.notify('item/completed', {
      ...this.place(parent),
      item: { ...item, status: isError ? 'failed' : 'completed', aggregatedOutput: output, exitCode: isError ? 1 : 0 },
    });
  }

  permission({ id, input }, signal) {
    this.approvalCount += 1;
    const requestId = 9000 + this.approvalCount;
    const item = this.items.get(id);
    return new Promise((resolve, reject) => {
      const onAbort = () => {
        this.approvals.delete(requestId);
        reject(new AbortedError());
      };
      signal?.addEventListener('abort', onAbort, { once: true });
      this.approvals.set(requestId, (decision) => {
        this.approvals.delete(requestId);
        signal?.removeEventListener('abort', onAbort);
        resolve(decision === 'accept');
      });
      emit({
        jsonrpc: '2.0',
        id: requestId,
        method: 'item/commandExecution/requestApproval',
        params: { threadId: this.thread, turnId: this.turnId, itemId: id, cwd: process.cwd(), command: item?.command ?? input.command ?? '' },
      });
    });
  }

  end() {
    this.complete('completed', null);
  }

  fail(message) {
    this.complete('failed', { message });
  }

  limit({ resetsAt, message }) {
    this.notify('account/rateLimits/updated', { rateLimits: { primary: { usedPercent: 100, resetsAt } } });
    this.complete('failed', { message, codexErrorInfo: 'usageLimitExceeded' });
  }

  stop() {
    exitAfterFlush(0);
    return new Promise(() => {});
  }

  crash({ code, stderr }) {
    exitAfterFlush(code, stderr);
    return new Promise(() => {});
  }
}

const textOf = (input) => (Array.isArray(input) ? input.map((part) => part.text ?? '').join('\n') : '');

const args = process.argv.slice(2);
if (args.includes('app-server')) {
  const io = new CodexIo(args);
  // The plugin hooks of setup use the app-server without a thread; a launch is recorded when a thread opens.
  readLines(process.stdin, (line) => io.receive(line), () => exitAfterFlush(0));
  runScript(io, { agent: 'codex', resumed: () => io.resumed }).catch((error) => exitAfterFlush(70, `fake codex: ${error.message}`));
} else {
  pluginCommand('codex', args);
}
