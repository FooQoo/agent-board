import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useRunLog } from './useRunLog';

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

function sse(frames: string, close = true): Response {
  const encoder = new TextEncoder();
  return new Response(
    new ReadableStream({
      start(controller) {
        controller.enqueue(encoder.encode(frames));
        if (close) controller.close();
      },
    }),
    { headers: { 'Content-Type': 'text/event-stream' } },
  );
}

const say = (seq: number) => JSON.stringify({ seq, kind: 'assistant_text', text: `m${seq}` });

describe('useRunLog', () => {
  it('reads the snapshot, the events and the end', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () =>
        sse(
          `event: snapshot\ndata: {"workId":4,"events":[${say(0)}],"nextSeq":1,"live":true}\n\n` +
            `id: 1\nevent: event\ndata: ${say(1)}\n\n` +
            'event: end\ndata: {"exitCode":0,"endedAt":5}\n\n',
        ),
      ),
    );
    const { result } = renderHook(() => useRunLog('p1', 7));
    await waitFor(() => expect(result.current.status).toBe('ended'));
    expect(result.current.log.events.map((e) => e.seq)).toEqual([0, 1]);
    expect(result.current.log.live).toBe(false);
    expect(result.current.log.end).toEqual({ exitCode: 0, endedAt: 5 });
  });

  it('opens again after the last event when the stream drops, and shows each event once', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const fetcher = vi
      .fn()
      .mockImplementationOnce(async () =>
        sse(
          `event: snapshot\ndata: {"workId":4,"events":[${say(0)},${say(1)}],"nextSeq":2,"live":true}\n\n`,
        ),
      )
      .mockImplementationOnce(async () =>
        sse(
          `event: snapshot\ndata: {"workId":4,"events":[${say(2)}],"nextSeq":3,"live":true}\n\n` +
            'event: end\ndata: {"exitCode":0,"endedAt":5}\n\n',
        ),
      );
    vi.stubGlobal('fetch', fetcher);
    const { result } = renderHook(() => useRunLog('p1', 7));
    await waitFor(() => expect(result.current.status).toBe('reconnecting'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1100);
    });
    await waitFor(() => expect(result.current.status).toBe('ended'));
    expect(fetcher.mock.calls[1]?.[0]).toBe('/api/projects/p1/tasks/7/run/log?after=1');
    expect(result.current.log.events.map((e) => e.seq)).toEqual([0, 1, 2]);
  });

  it('stops with the reason when the server refuses', async () => {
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
    const { result } = renderHook(() => useRunLog('p1', 7));
    await waitFor(() => expect(result.current.status).toBe('error'));
    expect(result.current.error).toBe('This card has no run.');
  });

  it('reads nothing while disabled', () => {
    const fetcher = vi.fn();
    vi.stubGlobal('fetch', fetcher);
    renderHook(() => useRunLog('p1', 7, { enabled: false }));
    expect(fetcher).not.toHaveBeenCalled();
  });

  it('adds the events of one frame in a single render', async () => {
    const encoder = new TextEncoder();
    let controller: ReadableStreamDefaultController<Uint8Array> | undefined;
    vi.stubGlobal(
      'fetch',
      vi.fn(
        async () =>
          new Response(
            new ReadableStream({
              start(c) {
                controller = c;
                c.enqueue(
                  encoder.encode(
                    'event: snapshot\ndata: {"workId":4,"events":[],"nextSeq":0,"live":true}\n\n',
                  ),
                );
              },
            }),
            { headers: { 'Content-Type': 'text/event-stream' } },
          ),
      ),
    );
    let renders = 0;
    const { result } = renderHook(() => {
      renders++;
      return useRunLog('p1', 7);
    });
    await waitFor(() => expect(result.current.status).toBe('open'));
    const before = renders;
    await act(async () => {
      for (let i = 0; i < 10; i++) {
        controller?.enqueue(encoder.encode(`id: ${i}\nevent: event\ndata: ${say(i)}\n\n`));
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    });
    await waitFor(() => expect(result.current.log.events).toHaveLength(10));
    expect(result.current.log.nextSeq).toBe(10);
    expect(renders - before).toBeLessThanOrEqual(3);
  });

  it('loads the runs before the first event and offers it only while there are some', async () => {
    const fetcher = vi.fn(async (url: string) => {
      if (String(url).includes('before=')) {
        return Response.json({ events: [{ seq: 1, kind: 'assistant_text', text: 'old' }] });
      }
      return sse(
        `event: snapshot\ndata: {"workId":4,"events":[${say(10)}],"nextSeq":11,"live":false,"earlierRuns":1}\n\n` +
          'event: end\ndata: {"exitCode":0,"endedAt":5}\n\n',
      );
    });
    vi.stubGlobal('fetch', fetcher);
    const { result } = renderHook(() => useRunLog('p1', 7));
    await waitFor(() => expect(result.current.loadEarlier).not.toBeNull());
    await act(async () => {
      await result.current.loadEarlier?.();
    });
    expect(String(fetcher.mock.calls.at(-1)?.[0])).toContain('before=10');
    expect(result.current.log.events.map((e) => e.seq)).toEqual([1, 10]);
    expect(result.current.loadEarlier).toBeNull();
  });

  it('goes on after the last event when a new run is followed, keeping what is shown', async () => {
    const fetcher = vi
      .fn()
      .mockImplementationOnce(async () =>
        sse(
          `event: snapshot\ndata: {"workId":4,"events":[${say(10)}],"nextSeq":11,"live":false}\n\n` +
            'event: end\ndata: {"exitCode":0,"endedAt":5}\n\n',
        ),
      )
      .mockImplementationOnce(async () =>
        sse(
          `event: snapshot\ndata: {"workId":5,"events":[${say(20)}],"nextSeq":21,"live":true}\n\n`,
          false,
        ),
      );
    vi.stubGlobal('fetch', fetcher);
    const { result, rerender } = renderHook(({ key }) => useRunLog('p1', 7, { followKey: key }), {
      initialProps: { key: 0 },
    });
    await waitFor(() => expect(result.current.status).toBe('ended'));
    rerender({ key: 1 });
    await waitFor(() => expect(result.current.log.live).toBe(true));
    expect(String(fetcher.mock.calls[1]?.[0])).toContain('after=10');
    expect(result.current.log.events.map((e) => e.seq)).toEqual([10, 20]);
    expect(result.current.log.end).toBeNull();
  });
});
