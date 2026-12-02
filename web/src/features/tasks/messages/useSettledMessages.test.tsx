import { QueryClient } from '@tanstack/react-query';
import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ChangedEvent, Message } from '@/shared/data/api/contracts';
import type { DataCore } from '@/shared/data/core';
import { DataProvider } from '@/shared/data/react';
import { canSetAside, parseSettled, type SettledApi, type SettledPage } from './model/settled';
import { useSettledMessages } from './useSettledMessages';

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

const message = (n: number, over: Partial<Message> = {}): Message => ({
  id: `Q-${n}`,
  type: 'question',
  from: 'ai',
  to: 'human',
  turn: null,
  title: `Question ${n}`,
  createdAt: '2026-11-20T09:00:00Z',
  tasks: [],
  epicId: null,
  ...over,
});

/** `count` messages from `Q-<from>` down; a page that is not the last names its last row. */
const page = (from: number, count: number, more: boolean): SettledPage => ({
  messages: Array.from({ length: count }, (_, i) => message(from - i)),
  nextCursor: more ? `c${from - count + 1}` : null,
  setAside: [],
});

afterEach(cleanup);

function setup(api: SettledApi) {
  const listeners = new Set<(event: ChangedEvent | null) => void>();
  const core = {
    queryClient: new QueryClient(),
    subscribeChanges: (listener: (event: ChangedEvent | null) => void) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  } as unknown as DataCore;
  let controller!: ReturnType<typeof useSettledMessages>;
  function Probe() {
    controller = useSettledMessages(api, PROJECT, 'question');
    return <p data-testid="ids">{controller.messages.map((m) => m.id).join(',')}</p>;
  }
  render(
    <DataProvider adapter={{} as never} core={core}>
      <Probe />
    </DataProvider>,
  );
  const emit = (event: ChangedEvent) =>
    act(async () => {
      for (const l of listeners) l(event);
    });
  return { emit, controller: () => controller };
}

const ids = () => screen.getByTestId('ids').textContent;

describe('useSettledMessages', () => {
  it('reads the first page and then the next one after the cursor the server gave', async () => {
    const list = vi
      .fn()
      .mockResolvedValueOnce(page(40, 20, true))
      .mockResolvedValueOnce(page(20, 20, false));
    const { controller } = setup({ list, setAside: vi.fn() });
    await waitFor(() => expect(ids()?.split(',')).toHaveLength(20));
    expect(list).toHaveBeenCalledWith(PROJECT, 'question', 20, null);
    expect(controller().hasMore).toBe(true);
    await act(async () => controller().loadMore());
    await waitFor(() => expect(ids()?.split(',')).toHaveLength(40));
    expect(list).toHaveBeenLastCalledWith(PROJECT, 'question', 20, 'c21');
    expect(controller().hasMore).toBe(false);
    // After the last page, asking for more reads nothing.
    await act(async () => controller().loadMore());
    expect(list).toHaveBeenCalledTimes(2);
  });

  it('keeps the rows read when the next page fails, and reads it again on retry', async () => {
    const list = vi
      .fn()
      .mockResolvedValueOnce(page(12, 2, true))
      .mockRejectedValueOnce(new Error('offline'))
      .mockResolvedValueOnce(page(10, 2, false));
    const { controller } = setup({ list, setAside: vi.fn() });
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11'));
    await act(async () => controller().loadMore());
    await waitFor(() => expect(controller().loadMoreFailed).toBe(true));
    expect(ids()).toBe('Q-12,Q-11');
    await act(async () => controller().loadMore());
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11,Q-10,Q-9'));
    expect(controller().loadMoreFailed).toBe(false);
  });

  it('keeps a message that comes on two pages once', async () => {
    const list = vi
      .fn()
      .mockResolvedValueOnce(page(12, 2, true))
      .mockResolvedValueOnce(page(11, 3, false));
    const { controller } = setup({ list, setAside: vi.fn() });
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11'));
    await act(async () => controller().loadMore());
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11,Q-10,Q-9'));
  });

  it('hides a message at once, and a refusal brings it back', async () => {
    const setAside = vi.fn().mockRejectedValueOnce(new Error('no')).mockResolvedValue(undefined);
    const { controller } = setup({ list: vi.fn().mockResolvedValue(page(12, 3, false)), setAside });
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11,Q-10'));
    await act(async () => controller().dismiss('Q-11'));
    await waitFor(() => expect(controller().failed).toBe(true));
    expect(ids()).toBe('Q-12,Q-11,Q-10');
    await act(async () => controller().dismiss('Q-11'));
    await waitFor(() => expect(ids()).toBe('Q-12,Q-10'));
    expect(controller().setAside.has('Q-11')).toBe(true);
    expect(setAside).toHaveBeenCalledWith(PROJECT, 'Q-11');
  });

  it('rereads the first page when the messages of the project change', async () => {
    const list = vi
      .fn()
      .mockResolvedValueOnce(page(12, 3, false))
      .mockResolvedValue(page(13, 3, false));
    const { emit } = setup({ list, setAside: vi.fn() });
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11,Q-10'));
    await emit({
      instanceId: 'i',
      seq: 1,
      projectId: PROJECT,
      changes: [{ resource: 'messages', id: PROJECT, facets: ['summary'] }],
    });
    await waitFor(() => expect(ids()).toBe('Q-13,Q-12,Q-11'));
  });

  it('reads the pages loaded again when the messages change, so none is lost', async () => {
    const list = vi.fn(async (_p: string, _k: string, _l: number, cursor: string | null) =>
      cursor === null ? page(12, 2, true) : page(10, 2, false),
    );
    const { emit, controller } = setup({ list, setAside: vi.fn() });
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11'));
    await act(async () => controller().loadMore());
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11,Q-10,Q-9'));
    await emit({
      instanceId: 'i',
      seq: 1,
      projectId: PROJECT,
      changes: [{ resource: 'messages', id: PROJECT, facets: ['summary'] }],
    });
    // Both pages are read again, the second after the cursor the new first page gives.
    await waitFor(() => expect(list).toHaveBeenCalledTimes(4));
    expect(list).toHaveBeenLastCalledWith(PROJECT, 'question', 20, 'c11');
    expect(ids()).toBe('Q-12,Q-11,Q-10,Q-9');
    expect(controller().hasMore).toBe(false);
  });

  it('leaves another project and other resources alone', async () => {
    const list = vi.fn().mockResolvedValue(page(12, 2, false));
    const { emit } = setup({ list, setAside: vi.fn() });
    await waitFor(() => expect(ids()).toBe('Q-12,Q-11'));
    await emit({
      instanceId: 'i',
      seq: 1,
      projectId: 'ffffffffffffffffffffffffffffffff',
      changes: [{ resource: 'messages', id: 'x', facets: ['summary'] }],
    });
    await emit({
      instanceId: 'i',
      seq: 2,
      projectId: PROJECT,
      changes: [{ resource: 'task', id: '1', facets: ['summary'] }],
    } as unknown as ChangedEvent);
    expect(list).toHaveBeenCalledTimes(1);
  });
});

describe('canSetAside', () => {
  it('allows a finished message and an answer no AI took in, and nothing that waits', () => {
    expect(canSetAside(message(1, { turn: null }))).toBe(true);
    expect(canSetAside(message(2, { turn: 'ai' }))).toBe(true);
    expect(canSetAside(message(3, { turn: 'human' }))).toBe(false);
    expect(canSetAside(message(4, { type: 'request', from: 'human', to: 'ai', turn: 'ai' }))).toBe(
      false,
    );
  });
});

describe('parseSettled', () => {
  it('keeps the well formed messages, the cursor, and the set-aside IDs', () => {
    const parsed = parseSettled({
      messages: [message(1), { id: 5 }],
      nextCursor: 'abc',
      setAside: ['Q-9', 3],
    });
    expect(parsed.messages.map((m) => m.id)).toEqual(['Q-1']);
    expect(parsed.nextCursor).toBe('abc');
    expect(parsed.setAside).toEqual(['Q-9']);
    expect(parseSettled({ messages: [], nextCursor: null }).nextCursor).toBeNull();
    expect(parseSettled({ messages: [], nextCursor: 7 }).nextCursor).toBeNull();
    expect(() => parseSettled({})).toThrow();
  });
});
