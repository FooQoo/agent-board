// A fake `claude`. Started the way the board's own agent starts it (`claude -p --input-format stream-json
// --output-format stream-json ...`), it prints the JSON lines the real CLI prints, in the shapes of
// src/system/providers/acp_agent/claude/items.rs, and plays a script (see engine.mjs). Started with the plugin commands that
// `agboard setup` runs, it answers those (plugin.mjs).
import { runChat } from './chat.mjs';
import { runScript } from './engine.mjs';
import { pluginCommand } from './plugin.mjs';
import { AbortedError, Mailbox, emit, exitAfterFlush, readLines, recordLaunch } from './util.mjs';

class ClaudeIo {
  constructor(args) {
    this.args = args;
    this.resumed = args.includes('--resume');
    const flag = args.indexOf(this.resumed ? '--resume' : '--session-id');
    this.session = flag >= 0 ? args[flag + 1] : 'fake-session';
    this.mailbox = new Mailbox();
    this.turnOpen = false;
    this.started = false;
    this.interruptHandlers = [];
    this.permissions = new Map();
    this.permissionCount = 0;
    this.input = true;
  }

  receive(line) {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      return;
    }
    switch (message.type) {
      case 'user': {
        const content = message.message?.content;
        const text = Array.isArray(content) ? content.map((block) => block.text ?? '').join('\n') : String(content ?? '');
        if (!this.started) {
          this.started = true;
          emit({ type: 'system', subtype: 'init', session_id: this.session, cwd: process.cwd() });
        }
        this.turnOpen = true;
        this.mailbox.push(text);
        break;
      }
      case 'control_request': {
        const subtype = message.request?.subtype;
        emit({ type: 'control_response', response: { subtype: 'success', request_id: message.request_id, response: {} } });
        if (subtype === 'interrupt' && this.turnOpen) {
          this.turnOpen = false;
          this.interruptHandlers.forEach((handler) => handler());
          this.result({ isError: false, text: 'interrupted' });
        }
        break;
      }
      case 'control_response': {
        const pending = this.permissions.get(message.response?.request_id);
        if (pending) pending(message.response?.response?.behavior === 'allow');
        break;
      }
      default:
        break;
    }
  }

  onInterrupt(handler) {
    this.interruptHandlers.push(handler);
  }

  nextMessage(signal) {
    return this.mailbox.next(signal);
  }

  assistant(blocks, parent) {
    const line = { type: 'assistant', message: { role: 'assistant', content: blocks }, session_id: this.session };
    if (parent) line.parent_tool_use_id = parent;
    emit(line);
  }

  say(text, parent) {
    this.assistant([{ type: 'text', text }], parent);
  }

  toolCall({ id, name, input, parent }) {
    this.assistant([{ type: 'tool_use', id, name, input }], parent);
  }

  toolResult({ id, output, isError, parent }) {
    const line = {
      type: 'user',
      message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: id, content: output, is_error: isError }] },
      session_id: this.session,
    };
    if (parent) line.parent_tool_use_id = parent;
    emit(line);
  }

  permission({ id, name, input }, signal) {
    this.permissionCount += 1;
    const requestId = `fake-permission-${this.permissionCount}`;
    return new Promise((resolve, reject) => {
      const onAbort = () => {
        this.permissions.delete(requestId);
        reject(new AbortedError());
      };
      signal?.addEventListener('abort', onAbort, { once: true });
      this.permissions.set(requestId, (allowed) => {
        this.permissions.delete(requestId);
        signal?.removeEventListener('abort', onAbort);
        resolve(allowed);
      });
      emit({ type: 'control_request', request_id: requestId, request: { subtype: 'can_use_tool', tool_name: name, input, tool_use_id: id } });
    });
  }

  result({ isError, text }) {
    this.turnOpen = false;
    emit({ type: 'result', subtype: 'success', is_error: isError, result: text, session_id: this.session });
  }

  end() {
    this.result({ isError: false, text: 'ok' });
  }

  fail(message) {
    this.result({ isError: true, text: message });
  }

  limit({ resetsAt, message }) {
    emit({ type: 'rate_limit_event', rate_limit_info: { status: 'rejected', resetsAt } });
    this.result({ isError: true, text: message });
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

const args = process.argv.slice(2);
if (args[0] === 'chat') {
  runChat('claude', args.slice(1));
} else if (args.includes('-p') || args.includes('--input-format')) {
  const io = new ClaudeIo(args);
  recordLaunch('claude', { args, cwd: process.cwd(), resumed: io.resumed, session: io.session });
  readLines(process.stdin, (line) => io.receive(line), () => exitAfterFlush(0));
  runScript(io, { agent: 'claude', resumed: io.resumed }).catch((error) => exitAfterFlush(70, `fake claude: ${error.message}`));
} else {
  pluginCommand('claude', args);
}
