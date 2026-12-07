import { QueryClient } from '@tanstack/react-query';
import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ChangedEvent, Message } from '@/shared/data/api/contracts';
import type { DataCore } from '@/shared/data/core';
import { DataProvider } from '@/shared/data/react';
import type { MessagesApi } from './model/messages';
import type { SettledPage } from './model/settled';
import { useListedMessages } from './useListedMessages';

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

const question = (turn: Message['turn']): Message => ({
  id: 'Q-1',
  type: 'question',
  from: 'ai',
  to: 'human',
  turn,
  title: 'Question 1',
  createdAt: '2026-11-20T09:00:00Z',
  tasks: [],
  epicId: null,
});

afterEach(cleanup);

function setup(pages: { current: SettledPage }, open: Message[], openId: string | null) {
  const listeners = new Set<(event: ChangedEvent | null) => void>();
  const core = {
    queryClient: new QueryClient(),
    subscribeChanges: (listener: (event: ChangedEvent | null) => void) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  } as unknown as DataCore;
  const api = {
    settled: {
      list: vi.fn(async (_project: string, kind: string) =>
        kind === 'question' ? pages.current : { messages: [], nextCursor: null, setAside: [] },
      ),
      setAside: vi.fn(),
    },
  } as unknown as Pick<MessagesApi, 'settled'>;
  const wrapper = ({ children }: { children: ReactNode }) => (
    <DataProvider adapter={{} as never} core={core}>
      {children}
    </DataProvider>
  );
  const view = renderHook(
    (props: { open: Message[]; openId: string | null }) =>
      useListedMessages(api, PROJECT, props.open, props.openId),
    { wrapper, initialProps: { open, openId } },
  );
  const changed = () =>
    act(async () => {
      const event = {
        projectId: PROJECT,
        changes: [{ resource: 'messages' }],
      } as unknown as ChangedEvent;
      for (const listener of listeners) listener(event);
    });
  return { view, changed };
}

describe('useListedMessages', () => {
  it('takes the person back to the list when the open message closes, whichever list is read first', async () => {
    const pages = { current: { messages: [], nextCursor: null, setAside: [] } as SettledPage };
    const { view, changed } = setup(pages, [question('human')], 'Q-1');
    await waitFor(() => expect(view.result.current.listed?.turn).toBe('human'));

    // The finished pages are read first and list the question as over while the open list still has it.
    pages.current = { messages: [question(null)], nextCursor: null, setAside: [] };
    await changed();
    await waitFor(() => expect(view.result.current.shown.some((m) => m.turn === null)).toBe(true));
    // Then the open list drops it: it is only on the finished page now, and the person goes back.
    view.rerender({ open: [], openId: 'Q-1' });
    expect(view.result.current.listed).toBeNull();
  });

  it('keeps a finished message that the person opened from the finished list', async () => {
    const pages = {
      current: { messages: [question(null)], nextCursor: null, setAside: [] } as SettledPage,
    };
    const { view } = setup(pages, [], null);
    await waitFor(() => expect(view.result.current.shown).toHaveLength(1));
    view.rerender({ open: [], openId: 'Q-1' });
    expect(view.result.current.listed?.turn).toBeNull();
  });

  it('leaves out a request set aside in every state, but not an open question with that ID', async () => {
    const request = (id: string, turn: Message['turn'], plan?: Message['plan']): Message => ({
      ...question(turn),
      id,
      type: 'request',
      from: 'human',
      to: 'ai',
      title: id,
      ...(plan ? { plan } : {}),
    });
    const stopped = {
      state: 'failed',
      endedAt: '2026-11-20T10:00:00Z',
      cards: [7],
      epicId: null,
      failure: 'stopped',
    } as Message['plan'];
    const open = [
      question('human'),
      request('Q-2', 'ai'),
      request('Q-3', 'human', stopped),
      request('Q-4', 'ai'),
    ];
    const pages = {
      current: { messages: [], nextCursor: null, setAside: ['Q-1', 'Q-2', 'Q-3'] } as SettledPage,
    };
    const { view } = setup(pages, open, null);
    // The open question stays; the requests set aside go, even while their plan is listed as over.
    await waitFor(() => expect(view.result.current.shown.map((m) => m.id)).toEqual(['Q-1', 'Q-4']));
  });
});
