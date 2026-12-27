import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectId } from '../src/shared/model/types';

const postTask = vi.fn();
vi.mock('../src/shared/api/write', () => ({ postTask: (...args: unknown[]) => postTask(...args) }));

const { sendTasks } = await import('../src/features/backlog/send');
const { useBacklogSend } = await import('../src/features/backlog/useBacklogSend');
const { useBacklogMove } = await import('../src/features/backlog/useBacklogMove');
const { useLaneSelection } = await import('../src/features/backlog/useSelection');

const PROJECT = 'a1b2c3d4e5f60718293a4b5c6d7e8f90' as ProjectId;

beforeEach(() => postTask.mockReset());

describe('sendTasks', () => {
  it('sends the cards to Todo in one request and reports what moved', async () => {
    postTask.mockResolvedValueOnce({ sent: [1, 2, 3, 4], epics: [{ epicId: 'HOTL', count: 3 }] });
    const outcome = await sendTasks(PROJECT, [1, 3]);
    expect(outcome).toEqual({
      sent: [1, 2, 3, 4],
      failed: [],
      moved: { total: 4, epics: [{ epicId: 'HOTL', count: 3 }] },
    });
    expect(postTask).toHaveBeenCalledTimes(1);
    expect(postTask.mock.calls[0]?.[0]).toBe(`/api/projects/${PROJECT}/tasks/send`);
    expect(postTask.mock.calls[0]?.[1]).toEqual({ taskIds: [1, 3] });
  });

  it('counts a request that moved nothing as sent, and a refused one as failed', async () => {
    postTask.mockResolvedValueOnce({ sent: [], epics: [] });
    expect(await sendTasks(PROJECT, [1])).toEqual({ sent: [1], failed: [], moved: null });
    postTask.mockRejectedValueOnce(new Error('no'));
    expect(await sendTasks(PROJECT, [1, 2])).toEqual({ sent: [], failed: [1, 2] });
  });

  it('moves to Doing or Done one card after another and reports the ones that failed', async () => {
    postTask
      .mockResolvedValueOnce({})
      .mockRejectedValueOnce(new Error('no'))
      .mockResolvedValueOnce({});
    const outcome = await sendTasks(PROJECT, [1, 2, 3], 'doing');
    expect(outcome).toEqual({ sent: [1, 3], failed: [2] });
    expect(postTask.mock.calls.map((call) => call[0])).toEqual([
      `/api/projects/${PROJECT}/tasks/1/move`,
      `/api/projects/${PROJECT}/tasks/2/move`,
      `/api/projects/${PROJECT}/tasks/3/move`,
    ]);
  });
});

describe('useBacklogSend with epics', () => {
  it('says in a notice which epic moved to Todo, and how many cards', async () => {
    postTask.mockResolvedValue({
      sent: [1, 2, 3, 4],
      epics: [{ epicId: 'HOTL', count: 4 }],
    });
    const { result } = renderHook(() => useBacklogSend(PROJECT, vi.fn()));
    act(() => {
      result.current.request([2]);
    });
    await waitFor(() => expect(result.current.movedNotice).not.toBeNull());
    expect(result.current.movedNotice).toBe('Epic HOTL: 4 cards moved to Todo');
    expect(postTask.mock.calls[0]?.[1]).toEqual({ taskIds: [2] });
    act(() => result.current.dismissMovedNotice());
    expect(result.current.movedNotice).toBeNull();
  });
});

describe('useBacklogSend', () => {
  it('sends at once without a warning and shows no notice', async () => {
    postTask.mockResolvedValue({ sent: [1], epics: [] });
    const onSent = vi.fn();
    const { result } = renderHook(() => useBacklogSend(PROJECT, onSent));
    let started = false;
    act(() => {
      started = result.current.request([1]);
    });
    expect(started).toBe(true);
    await waitFor(() => expect(onSent).toHaveBeenCalled());
    expect(postTask).toHaveBeenCalledTimes(1);
    expect(result.current.notice).toBeNull();
  });

  it('sends the cards of an epic with the epic route', async () => {
    postTask.mockResolvedValue({ sent: [1, 2] });
    const { result } = renderHook(() => useBacklogSend(PROJECT, vi.fn()));
    act(() => {
      result.current.request([1], 'EPIC-1');
    });
    await waitFor(() => expect(postTask).toHaveBeenCalled());
    expect(postTask.mock.calls[0]?.[0]).toBe(`/api/projects/${PROJECT}/epics/EPIC-1/send`);
    expect(postTask.mock.calls[0]?.[1]).toEqual({ taskIds: [1] });
  });

  it('says that nothing changed when every card fails', async () => {
    postTask.mockRejectedValueOnce(new Error('no'));
    const { result } = renderHook(() => useBacklogSend(PROJECT, vi.fn()));
    act(() => {
      result.current.request([1]);
    });
    await waitFor(() =>
      expect(result.current.notice).toBe('Could not send to Todo. Nothing was changed.'),
    );
  });
});

describe('useBacklogSend to another lane', () => {
  it('moves cards to Doing with the move route and shows no notice', async () => {
    postTask.mockResolvedValue({});
    const { result } = renderHook(() => useBacklogSend(PROJECT, vi.fn()));
    act(() => {
      result.current.request([1], undefined, 'doing');
    });
    await waitFor(() => expect(postTask).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(result.current.busy).toBe(false));
    expect(result.current.notice).toBeNull();
    expect(postTask.mock.calls[0]?.[0]).toBe(`/api/projects/${PROJECT}/tasks/1/move`);
    expect(postTask.mock.calls[0]?.[1]).toEqual({
      taskStatus: 'doing',
      fromStatus: 'backlog',
    });
  });

  it('names the lane when nothing could be moved', async () => {
    postTask.mockRejectedValueOnce(new Error('no'));
    const { result } = renderHook(() => useBacklogSend(PROJECT, vi.fn()));
    act(() => {
      result.current.request([1], undefined, 'doing');
    });
    await waitFor(() =>
      expect(result.current.notice).toBe('Could not move to Doing. Nothing was changed.'),
    );
  });
});

describe('useBacklogMove', () => {
  const hooks = () => ({
    apply: vi.fn(),
    settle: vi.fn(),
    revert: vi.fn(),
    onDone: vi.fn(),
    refusal: () => 'refused',
  });

  it('shows the card in the target lane before the server answers, and says nothing when it went', async () => {
    let answer: (value: unknown) => void = () => {};
    postTask.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const callbacks = hooks();
    const { result } = renderHook(() => useBacklogMove(PROJECT, callbacks));
    act(() => result.current.request(1));
    // Applied while the request is still open: the one request is the single-card send route.
    expect(callbacks.apply).toHaveBeenCalledWith(1, 'todo');
    expect(callbacks.settle).not.toHaveBeenCalled();
    expect(callbacks.onDone).not.toHaveBeenCalled();
    await waitFor(() => expect(postTask).toHaveBeenCalledTimes(1));
    expect(postTask.mock.calls[0]?.[0]).toBe(`/api/projects/${PROJECT}/tasks/1/send`);
    await act(async () => answer({}));
    await waitFor(() => expect(callbacks.onDone).toHaveBeenCalled());
    expect(callbacks.revert).not.toHaveBeenCalled();
    expect(result.current.notice).toBeNull();
  });

  it('puts the card back and says why when the server refuses', async () => {
    postTask.mockRejectedValueOnce(new Error('no'));
    const callbacks = hooks();
    const { result } = renderHook(() => useBacklogMove(PROJECT, callbacks));
    act(() => result.current.request(1, 'doing'));
    await waitFor(() => expect(callbacks.revert).toHaveBeenCalledWith(1));
    expect(callbacks.apply).toHaveBeenCalledWith(1, 'doing');
    expect(callbacks.settle).not.toHaveBeenCalled();
    expect(result.current.notice).toBe('refused');
  });
});

describe('useLaneSelection with every card preselected (the Done lane archive)', () => {
  it('picks every card on entering, toggles, and counts', () => {
    const { result } = renderHook(() => useLaneSelection([1, 2, 3], { preselect: true }));
    expect(result.current.picked).toEqual([]);
    act(() => result.current.enter());
    expect(result.current.selecting).toBe(true);
    expect(result.current.picked).toEqual([1, 2, 3]);
    act(() => result.current.toggle(2));
    expect(result.current.picked).toEqual([1, 3]);
    act(() => result.current.toggle(2));
    expect(result.current.picked).toEqual([1, 2, 3]);
  });

  it('can be emptied by hand without ending the mode, and leaving picks nothing', () => {
    const { result } = renderHook(() => useLaneSelection([1, 2], { preselect: true }));
    act(() => result.current.enter());
    act(() => result.current.toggle(1));
    act(() => result.current.toggle(2));
    expect(result.current.picked).toEqual([]);
    expect(result.current.selecting).toBe(true);
    act(() => result.current.leave());
    expect(result.current.selecting).toBe(false);
    act(() => result.current.enter());
    expect(result.current.picked).toEqual([1, 2]);
  });

  it('ends the mode once every picked card has left the lane (they were archived)', () => {
    const { result, rerender } = renderHook(
      ({ ids }) => useLaneSelection(ids, { preselect: true }),
      {
        initialProps: { ids: [1, 2] },
      },
    );
    act(() => result.current.enter());
    rerender({ ids: [] });
    expect(result.current.selecting).toBe(false);
    rerender({ ids: [3] });
    expect(result.current.selecting).toBe(false);
  });

  it('keeps a card that arrives while picking unpicked', () => {
    const { result, rerender } = renderHook(
      ({ ids }) => useLaneSelection(ids, { preselect: true }),
      {
        initialProps: { ids: [1, 2] },
      },
    );
    act(() => result.current.enter());
    rerender({ ids: [1, 2, 3] });
    expect(result.current.picked).toEqual([1, 2]);
  });
});
