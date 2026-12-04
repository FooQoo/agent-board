// A fake external ACP provider: the command a registered provider runs (`agboard provider add -- <this command>`).
// It speaks the Agent Client Protocol over stdio, as `tests/fixtures/fake_acp_agent.py` does, and plays a script (see
// engine.mjs). It can resume a session (`session/resume`) and takes notes through the steering extension
// (`_session/steering`).
import { runScript } from './engine.mjs';
import { AbortedError, Mailbox, emit, exitAfterFlush, readLines, recordLaunch } from './util.mjs';

const rpc = (message) => emit({ jsonrpc: '2.0', ...message });

class ProviderIo {
  constructor(args) {
    this.args = args;
    this.resumed = false;
    this.session = 'fake-acp-session';
    this.mailbox = new Mailbox();
    this.turnOpen = false;
    this.promptId = null;
    this.interruptHandlers = [];
    this.permissions = new Map();
    this.permissionCount = 0;
  }

  receive(line) {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      return;
    }
    const { id, method, params } = message;
    if (method === undefined) {
      const pending = this.permissions.get(id);
      if (pending) pending(message.result?.outcome);
      return;
    }
    switch (method) {
      case 'initialize':
        rpc({
          id,
          result: {
            protocolVersion: 1,
            agentCapabilities: { loadSession: false, sessionCapabilities: { resume: {} } },
            authMethods: [],
            agentInfo: { name: 'fake-provider', title: 'Fake provider', version: '1.0.0' },
            _meta: { steering: { supported: true } },
          },
        });
        break;
      case 'session/new':
        recordLaunch('provider', { args: this.args, cwd: process.cwd(), resumed: false, session: this.session });
        rpc({ id, result: { sessionId: this.session } });
        break;
      case 'session/resume':
      case 'session/load':
        this.resumed = true;
        this.session = params?.sessionId ?? this.session;
        recordLaunch('provider', { args: this.args, cwd: process.cwd(), resumed: true, session: this.session });
        rpc({ id, result: {} });
        break;
      case 'session/set_mode':
        rpc({ id, result: {} });
        break;
      case 'session/prompt':
        this.promptId = id;
        this.turnOpen = true;
        this.mailbox.push(textOf(params?.prompt));
        break;
      case '_session/steering':
        if (this.turnOpen) {
          rpc({ id, result: { outcome: 'injected' } });
          this.mailbox.push(textOf(params?.prompt));
        } else {
          rpc({ id, result: { outcome: 'promptRequired', reason: 'noRunningTurn' } });
        }
        break;
      case 'session/cancel':
        if (this.turnOpen) {
          this.interruptHandlers.forEach((handler) => handler());
          this.finish({ result: { stopReason: 'cancelled' } });
        }
        break;
      default:
        if (id !== undefined) rpc({ id, error: { code: -32601, message: 'Method not found' } });
    }
  }

  onInterrupt(handler) {
    this.interruptHandlers.push(handler);
  }

  nextMessage(signal) {
    return this.mailbox.next(signal);
  }

  update(update) {
    rpc({ method: 'session/update', params: { sessionId: this.session, update } });
  }

  say(text) {
    this.update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } });
  }

  toolCall({ id, name, input }) {
    const title = input.command ?? input.file_path ?? input.description ?? name;
    this.update({
      sessionUpdate: 'tool_call',
      toolCallId: id,
      title,
      kind: name === 'Bash' ? 'execute' : name === 'Read' ? 'read' : 'other',
      status: 'in_progress',
      rawInput: input,
    });
  }

  toolResult({ id, output, isError }) {
    this.update({ sessionUpdate: 'tool_call_update', toolCallId: id, status: isError ? 'failed' : 'completed', rawOutput: output });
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
      this.permissions.set(requestId, (outcome) => {
        this.permissions.delete(requestId);
        signal?.removeEventListener('abort', onAbort);
        resolve(outcome?.outcome === 'selected' && outcome.optionId !== 'reject');
      });
      rpc({
        id: requestId,
        method: 'session/request_permission',
        params: {
          sessionId: this.session,
          toolCall: { toolCallId: id, title: input.command ?? name, kind: name === 'Bash' ? 'execute' : 'other', status: 'pending', rawInput: input },
          options: [
            { optionId: 'allow-once', name: 'Yes', kind: 'allow_once' },
            { optionId: 'reject', name: 'No', kind: 'reject_once' },
          ],
        },
      });
    });
  }

  finish(body) {
    this.turnOpen = false;
    rpc({ id: this.promptId, ...body });
  }

  end() {
    this.finish({ result: { stopReason: 'end_turn' } });
  }

  fail(message) {
    this.finish({ error: { code: -32603, message } });
  }

  limit({ resetsAt, message }) {
    this.finish({ error: { code: -32603, message, data: { errorKind: 'rate_limit', rateLimit: { status: 'rejected', resetsAt } } } });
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

const textOf = (blocks) => (Array.isArray(blocks) ? blocks.map((block) => block.text ?? '').join('\n') : '');

const io = new ProviderIo(process.argv.slice(2));
readLines(process.stdin, (line) => io.receive(line), () => exitAfterFlush(0));
runScript(io, { agent: 'provider', resumed: () => io.resumed }).catch((error) => exitAfterFlush(70, `fake provider: ${error.message}`));
