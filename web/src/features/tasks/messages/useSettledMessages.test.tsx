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

const page = (from: number, count: number, more: boolean): SettledPage => ({
  messages: Array.from({ length: count }, (_, i) => message(from - i)),
  more,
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
  it('reads the first ten and then the next ten from the offset of the messages shown', async () => {
    const list = vi
      .fn()
      .mockResolvedValueOnce(page(30, 10, true))
      .mockResolvedValueOnce(page(20, 10, false));
    const { controller } = setup({ list, setAside: vi.fn() });
    await waitFor(() => expect(ids()?.split(',')).toHaveLength(10));
    expect(list).toHaveBeenCalledWith(PROJECT, 'question', 10, 0);
    expect(controller().more).toBe(true);
    await act(async () => controller().loadMore());
    await waitFor(() => expect(ids()?.split(',')).toHaveLength(20));
    expect(list).toHaveBeenLastCalledWith(PROJECT, 'question', 10, 10);
    expect(controller().more).toBe(false);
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

  it('keeps the pages read at the end of the list when the messages change', async () => {
    const list = vi
      .fn()
      .mockResolvedValueOnce(page(12, 2, true))
      .mockResolvedValueOnce(page(10, 2, false))
      .mockResolvedValue(page(12, 2, true));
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
    await waitFor(() => expect(list).toHaveBeenCalledTimes(3));
    expect(ids()).toBe('Q-12,Q-11,Q-10,Q-9');
    expect(controller().more).toBe(false);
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
  it('keeps the well formed messages and the set-aside IDs', () => {
    const parsed = parseSettled({
      messages: [message(1), { id: 5 }],
      more: true,
      setAside: ['Q-9', 3],
    });
    expect(parsed.messages.map((m) => m.id)).toEqual(['Q-1']);
    expect(parsed.more).toBe(true);
    expect(parsed.setAside).toEqual(['Q-9']);
    expect(() => parseSettled({})).toThrow();
  });
});
