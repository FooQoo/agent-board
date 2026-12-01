import { authHeaders, projectPath } from '../../../shared/api/http';
import type { ProjectId } from '../../../shared/api/contracts';
import type { EarlierPage } from './runLogModel';

export interface SseFrame {
  event: string;
  id: string | null;
  data: string;
}

/** Cuts a server-sent event stream into frames, whatever the size of the pieces it arrives in. */
export class SseParser {
  private buffer = '';
  private event = '';
  private id: string | null = null;
  private data: string[] = [];

  push(chunk: string): SseFrame[] {
    this.buffer += chunk;
    const frames: SseFrame[] = [];
    for (;;) {
      const match = /\r\n|\n|\r/.exec(this.buffer);
      if (!match) return frames;
      // A lone CR at the very end may be the first half of a CRLF; wait for the next piece.
      if (match[0] === '\r' && match.index === this.buffer.length - 1) return frames;
      const line = this.buffer.slice(0, match.index);
      this.buffer = this.buffer.slice(match.index + match[0].length);
      const frame = this.line(line);
      if (frame) frames.push(frame);
    }
  }

  private line(line: string): SseFrame | null {
    if (line === '') {
      const frame =
        this.event === '' && this.data.length === 0
          ? null
          : { event: this.event || 'message', id: this.id, data: this.data.join('\n') };
      this.event = '';
      this.data = [];
      return frame;
    }
    if (line.startsWith(':')) return null;
    const colon = line.indexOf(':');
    const field = colon < 0 ? line : line.slice(0, colon);
    const raw = colon < 0 ? '' : line.slice(colon + 1);
    const value = raw.startsWith(' ') ? raw.slice(1) : raw;
    if (field === 'event') this.event = value;
    else if (field === 'data') this.data.push(value);
    else if (field === 'id') this.id = value;
    return null;
  }
}

/** The log could not be opened: the server's answer, or no answer at all (`status` 0). */
export class RunLogError extends Error {
  constructor(
    message: string,
    readonly status: number,
  ) {
    super(message);
  }

  /** A refusal that asking again will not change. */
  get final(): boolean {
    return this.status >= 400 && this.status < 500;
  }
}

export interface RunLogRequest {
  projectId: ProjectId;
  taskId: number;
  /** The request whose planning run this is: the log is then the request's, and `taskId` is unused. */
  requestId?: string;
  /** The epic whose run this is: the log is then the epic's, and `taskId` is unused. */
  epicId?: string;
  /** Only the events after this number. */
  after?: number;
  workId?: number;
  signal?: AbortSignal;
}

/**
 * Reads the run's log stream and hands every frame over until the stream closes. It uses `fetch`
 * and not `EventSource`, so the page's token goes with the request. Resolves when the server
 * closes the stream; rejects with a `RunLogError` when it cannot be opened or breaks.
 */
/** The route of a run log's owner: a card, the request whose planning run it is, or an epic. */
export function ownerPath(
  projectId: ProjectId,
  owner: { taskId: number; requestId?: string; epicId?: string },
): string {
  if (owner.epicId !== undefined) {
    return `${projectPath(projectId)}/epics/${encodeURIComponent(owner.epicId)}`;
  }
  return owner.requestId === undefined
    ? `${projectPath(projectId)}/tasks/${owner.taskId}`
    : `${projectPath(projectId)}/messages/${encodeURIComponent(owner.requestId)}`;
}

export async function readRunLog(
  request: RunLogRequest,
  onFrame: (frame: SseFrame) => void,
): Promise<void> {
  const query = new URLSearchParams();
  if (request.after !== undefined) query.set('after', String(request.after));
  if (request.workId !== undefined) query.set('workId', String(request.workId));
  const suffix = query.size > 0 ? `?${query.toString()}` : '';
  let response: Response;
  try {
    response = await fetch(`${ownerPath(request.projectId, request)}/run/log${suffix}`, {
      cache: 'no-store',
      signal: request.signal,
      headers: { Accept: 'text/event-stream', ...authHeaders() },
    });
  } catch (cause) {
    if (request.signal?.aborted) return;
    throw new RunLogError(cause instanceof Error ? cause.message : 'Network error', 0);
  }
  if (!response.ok || !response.body) {
    const body = (await response.json().catch(() => null)) as { error?: unknown } | null;
    const reason =
      typeof body?.error === 'string' ? body.error : `Request failed (${response.status})`;
    throw new RunLogError(reason, response.status);
  }
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  const parser = new SseParser();
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return;
      for (const frame of parser.push(decoder.decode(value, { stream: true }))) onFrame(frame);
    }
  } catch (cause) {
    if (request.signal?.aborted) return;
    throw new RunLogError(cause instanceof Error ? cause.message : 'The stream broke', 0);
  }
}

/**
 * Reads the events of the runs before event `before` of the card's whole log: `GET …/run/log?before=`.
 * Rejects with a `RunLogError` when the server refuses or cannot be reached.
 */
export async function readEarlierRuns(request: {
  projectId: ProjectId;
  taskId: number;
  requestId?: string;
  epicId?: string;
  before: number;
  signal?: AbortSignal;
}): Promise<EarlierPage> {
  let response: Response;
  try {
    response = await fetch(
      `${ownerPath(request.projectId, request)}/run/log?before=${request.before}`,
      {
        cache: 'no-store',
        signal: request.signal,
        headers: { Accept: 'application/json', ...authHeaders() },
      },
    );
  } catch (cause) {
    throw new RunLogError(cause instanceof Error ? cause.message : 'Network error', 0);
  }
  const body = (await response.json().catch(() => null)) as
    | (Partial<EarlierPage> & { error?: unknown })
    | null;
  if (!response.ok || !body || !Array.isArray(body.events)) {
    const reason =
      typeof body?.error === 'string' ? body.error : `Request failed (${response.status})`;
    throw new RunLogError(reason, response.status);
  }
  return { ...body, events: body.events };
}
