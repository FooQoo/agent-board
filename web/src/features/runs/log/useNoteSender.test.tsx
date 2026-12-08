import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ProjectId } from '../../../shared/model/types';
import { fakeCore } from '../../../shared/data/react/test-support';
import { fetchTaskNotes } from './taskNotes';
import { useNoteSender } from './useNoteSender';
import { useTaskNotes } from './useTaskNotes';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const P1 = '0f1e2d3c4b5a69788796a5b4c3d2e1f0' as ProjectId;

const reply = (status: number, body: unknown) => ({
  ok: status >= 200 && status < 300,
  status,
  json: async () => body,
  text: async () => JSON.stringify(body),
});

describe('useNoteSender', () => {
  it('shows a note at once and drops its bubble when the server has it', async () => {
    const fetchMock = vi.fn(async () => reply(201, { request: { id: 'Q-3' }, liveWorkId: 12 }));
    vi.stubGlobal('fetch', fetchMock);
    const refresh = vi.fn(async () => {});
    const onSent = vi.fn();
    const { result } = renderHook(() => useNoteSender(P1, 7, { refresh, onSent }));
    let done: Promise<void> = Promise.resolve();
    act(() => {
      done = result.current.send('hello');
    });
    expect(result.current.locals).toMatchObject([{ text: 'hello', failure: null }]);
    await act(async () => {
      await done;
    });
    expect(result.current.locals).toEqual([]);
    expect(refresh).toHaveBeenCalledTimes(1);
    expect(onSent).toHaveBeenCalledWith(expect.objectContaining({ noteId: 'Q-3', liveWorkId: 12 }));
  });

  it('pins the note to the id the server gave it before the list is read again', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => reply(201, { request: { id: 'Q-3' }, liveWorkId: 12 })),
    );
    let release = () => {};
    const refresh = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          release = resolve;
        }),
    );
    const { result } = renderHook(() => useNoteSender(P1, 7, { refresh }));
    let done: Promise<void> = Promise.resolve();
    act(() => {
      done = result.current.send('hello');
    });
    expect(result.current.locals).toMatchObject([{ noteId: null, confirmed: null }]);
    await waitFor(() => expect(refresh).toHaveBeenCalled());
    expect(result.current.locals).toMatchObject([{ noteId: 'Q-3', confirmed: 'live' }]);
    await act(async () => {
      release();
      await done;
    });
    expect(result.current.locals).toEqual([]);
  });

  it('keeps a refused note with its reason and sends it again on retry', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(
        reply(409, {
          error: {
            code: 'conflict',
            message: 'the request was refused.',
            reason: 'The card is Done.',
          },
        }),
      )
      .mockResolvedValueOnce(reply(201, { request: { id: 'Q-4' } }));
    vi.stubGlobal('fetch', fetchMock);
    const { result } = renderHook(() => useNoteSender(P1, 7, { refresh: async () => {} }));
    await act(async () => {
      await result.current.send('again');
    });
    expect(result.current.locals).toMatchObject([{ text: 'again', failure: 'The card is Done.' }]);
    const id = result.current.locals[0]?.localId as string;
    await act(async () => {
      await result.current.retry(id);
    });
    expect(result.current.locals).toEqual([]);
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  it('takes back a stored note whose hand-over was refused before it sends again', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(reply(201, { request: { id: 'Q-5' }, deliveryRefused: 'No session.' }))
      .mockResolvedValueOnce(reply(200, { request: {} }))
      .mockResolvedValueOnce(reply(201, { request: { id: 'Q-6' }, resumedWorkId: 3 }));
    vi.stubGlobal('fetch', fetchMock);
    const onSent = vi.fn();
    const { result } = renderHook(() => useNoteSender(P1, 7, { refresh: async () => {}, onSent }));
    await act(async () => {
      await result.current.send('resume me');
    });
    expect(result.current.locals).toMatchObject([{ failure: 'No session.', noteId: 'Q-5' }]);
    const id = result.current.locals[0]?.localId as string;
    await act(async () => {
      await result.current.retry(id);
    });
    const urls = fetchMock.mock.calls.map((call) => String(call[0]));
    expect(urls[1]).toContain('/messages/Q-5/withdraw');
    expect(result.current.locals).toEqual([]);
    expect(onSent).toHaveBeenCalledWith(expect.objectContaining({ resumedWorkId: 3 }));
  });

  it('passes on the run the board started for the note, or the planning run', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(reply(201, { request: { id: 'Q-7' }, startedWorkId: 4 }))
      .mockResolvedValueOnce(reply(201, { request: { id: 'Q-8' }, plannedWorkId: 5 }));
    vi.stubGlobal('fetch', fetchMock);
    const onSent = vi.fn();
    const { result } = renderHook(() => useNoteSender(P1, 7, { refresh: async () => {}, onSent }));
    await act(async () => {
      await result.current.send('Start it.');
    });
    await act(async () => {
      await result.current.send('Revise it.');
    });
    expect(onSent).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({ startedWorkId: 4, plannedWorkId: null }),
    );
    expect(onSent).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({ startedWorkId: null, plannedWorkId: 5 }),
    );
    expect(result.current.locals).toEqual([]);
  });
});

describe('useTaskNotes', () => {
  it('reads the notes of the card, leaving a withdrawn one out, and again on a change', async () => {
    const body = {
      notes: [
        {
          id: 'Q-1',
          body: 'a',
          status: 'accepted',
          createdAt: '2026-11-30T10:00:00Z',
          delivery: { state: 'delivered', way: 'live', deliveredAt: '2026-11-30T10:00:01Z' },
        },
        { id: 'Q-2', body: 'b', status: 'withdrawn', createdAt: '2026-11-30T10:00:00Z' },
      ],
    };
    const fetchMock = vi.fn(async () => reply(200, body));
    vi.stubGlobal('fetch', fetchMock);
    const { wrapper } = fakeCore();
    const { result, rerender } = renderHook(
      ({ key }: { key: number }) => useTaskNotes(P1, 7, { refreshKey: key }),
      { wrapper, initialProps: { key: 1 } },
    );
    await waitFor(() => expect(result.current.notes).toHaveLength(1));
    expect(result.current.notes[0]).toMatchObject({ id: 'Q-1', state: 'delivered', way: 'live' });
    rerender({ key: 2 });
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));
    expect(await fetchTaskNotes(P1, 7)).toHaveLength(1);
  });
});

describe('sendNote with pictures', () => {
  it('sends each picture as an images part under the name the server stores', async () => {
    const fetchMock = vi.fn(async () => reply(201, { request: { id: 'Q-8' } }));
    vi.stubGlobal('fetch', fetchMock);
    const { sendNote } = await import('./sendNote');
    const file = new File(['x'], 'My shot.png', { type: 'image/png' });
    const outcome = await sendNote(P1, 7, 'see', [
      {
        id: 'i1',
        name: 'My shot.png',
        mediaType: 'image/png',
        size: 1,
        url: 'blob:x',
        source: 'local',
        file,
      },
    ]);
    expect(outcome.ok).toBe(true);
    const calls = fetchMock.mock.calls as unknown as [string, RequestInit][];
    const form = calls[0]?.[1].body as FormData;
    expect((form.get('images') as File).name).toBe('My_shot.png');
    expect(form.get('text')).toBe('see');
  });
});
