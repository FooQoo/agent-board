import { afterEach, describe, expect, it, vi } from 'vitest';
import { HttpError } from '../../../shared/api/errors';
import { SseParser, type SseFrame, readEarlierRuns, readRunLog } from './runLogApi';

afterEach(() => vi.unstubAllGlobals());

const STREAM =
  'event: snapshot\ndata: {"a":1}\n\n: keep-alive\n\nid: 4\nevent: event\ndata: {"seq":4}\n\nevent: end\r\ndata: {}\r\n\r\n';

describe('SseParser', () => {
  it('gives the same frames however the text is cut', () => {
    const whole = new SseParser().push(STREAM);
    expect(whole.map((f) => f.event)).toEqual(['snapshot', 'event', 'end']);
    expect(whole[1]).toEqual({ event: 'event', id: '4', data: '{"seq":4}' });
    const bytes = new SseParser();
    const split: SseFrame[] = [];
    for (const ch of STREAM) split.push(...bytes.push(ch));
    expect(split).toEqual(whole);
  });

  it('joins several data lines', () => {
    const frames = new SseParser().push('data: a\ndata: b\n\n');
    expect(frames).toEqual([{ event: 'message', id: null, data: 'a\nb' }]);
  });
});

function streamOf(...parts: string[]): Response {
  const encoder = new TextEncoder();
  return new Response(
    new ReadableStream({
      start(controller) {
        for (const part of parts) controller.enqueue(encoder.encode(part));
        controller.close();
      },
    }),
    { headers: { 'Content-Type': 'text/event-stream' } },
  );
}

describe('readRunLog', () => {
  it('sends the cursor and the token and hands over each frame', async () => {
    const fetcher = vi.fn(async () => streamOf(STREAM.slice(0, 20), STREAM.slice(20)));
    vi.stubGlobal('fetch', fetcher);
    const frames: string[] = [];
    await readRunLog({ projectId: 'p1', taskId: 7, after: 3, workId: 9 }, (f) =>
      frames.push(f.event),
    );
    expect(frames).toEqual(['snapshot', 'event', 'end']);
    const [url, init] = fetcher.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toBe('/api/projects/p1/tasks/7/run/log?after=3&workId=9');
    expect((init.headers as Record<string, string>).Accept).toBe('text/event-stream');
    expect(Object.keys(init.headers as object)).toContain('X-Agboard-Token');
  });

  it('rejects with the server reason and a final status for a refusal', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () =>
        Response.json(
          {
            error: {
              code: 'conflict',
              message: 'the request was refused.',
              reason: 'This card has no run.',
            },
          },
          { status: 404 },
        ),
      ),
    );
    const error = await readRunLog({ projectId: 'p1', taskId: 7 }, () => {}).catch((e) => e);
    expect(error).toBeInstanceOf(HttpError);
    expect(error.message).toBe('This card has no run.');
    expect(error.final).toBe(true);
  });

  it('treats a network failure as one worth retrying', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => {
        throw new TypeError('offline');
      }),
    );
    const error = await readRunLog({ projectId: 'p1', taskId: 7 }, () => {}).catch((e) => e);
    expect(error.status).toBe(0);
    expect(error.final).toBe(false);
  });

  it('reads the events before a number as JSON', async () => {
    const fetcher = vi.fn(async (_url: string) =>
      Response.json({ events: [{ seq: 3, kind: 'assistant_text', text: 'x' }], earlierRuns: 1 }),
    );
    vi.stubGlobal('fetch', fetcher);
    const page = await readEarlierRuns({ projectId: 'p1', taskId: 7, before: 40 });
    expect(String(fetcher.mock.calls[0]?.[0])).toContain('/tasks/7/run/log?before=40');
    expect(page.events.map((e) => e.seq)).toEqual([3]);
    expect(page.earlierRuns).toBe(1);
  });

  it('rejects when the earlier runs cannot be read', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () =>
        Response.json(
          {
            error: { code: 'conflict', message: 'the request was refused.', reason: 'Not today.' },
          },
          { status: 500 },
        ),
      ),
    );
    const error = await readEarlierRuns({ projectId: 'p1', taskId: 7, before: 40 }).catch((e) => e);
    expect(error).toBeInstanceOf(HttpError);
    expect(error.message).toBe('Not today.');
  });
});
