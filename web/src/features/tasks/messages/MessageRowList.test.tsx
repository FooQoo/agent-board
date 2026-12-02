import { QueryClient } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Message } from '@/shared/data/api/contracts';
import type { DataCore } from '@/shared/data/core';
import { DataProvider } from '@/shared/data/react';
import { Rows } from './MessageRowList';
import type { SettledApi, SettledPage } from './model/settled';
import { useSettledMessages } from './useSettledMessages';

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

const message = (n: number, over: Partial<Message> = {}): Message => ({
  id: `Q-${n}`,
  type: 'question',
  from: 'ai',
  to: 'human',
  turn: null,
  title: `Question ${n}`,
  createdAt: `2026-11-20T09:${String(60 - n).padStart(2, '0')}:00Z`,
  tasks: [],
  epicId: null,
  ...over,
});

/** Twenty-five finished questions, newest first, served ten at a time after a cursor. */
const ALL = Array.from({ length: 25 }, (_, i) => message(25 - i));
const pageAt = (limit: number, cursor: string | null): SettledPage => {
  const from = cursor === null ? 0 : ALL.findIndex((m) => m.id === cursor) + 1;
  const messages = ALL.slice(from, from + limit);
  const more = ALL.length > from + limit;
  return { messages, nextCursor: more ? (messages.at(-1)?.id ?? null) : null, setAside: [] };
};

afterEach(cleanup);

function setup(api: SettledApi, { active = true, open = [] as Message[] } = {}) {
  const core = {
    queryClient: new QueryClient(),
    subscribeChanges: () => () => {},
  } as unknown as DataCore;
  function List() {
    const settled = useSettledMessages(api, PROJECT, 'question');
    return (
      <Rows
        rows={[...open, ...settled.messages]}
        onOpen={() => {}}
        variant="dialog"
        settled={settled}
        active={active}
      />
    );
  }
  render(
    <DataProvider adapter={{} as never} core={core}>
      <List />
    </DataProvider>,
  );
}

const titles = () => screen.getAllByText(/^Question \d+$/).map((node) => node.textContent);

describe('Rows', () => {
  it('reads the next pages as the end comes into sight, each message once, and ends the list', async () => {
    const list = vi.fn(async (_p: string, _k: string, limit: number, cursor: string | null) =>
      pageAt(limit, cursor),
    );
    setup({ list, setAside: vi.fn() } as unknown as SettledApi, {
      open: [message(30, { turn: 'human' })],
    });
    await screen.findByTestId('message-list-end');
    expect(titles()).toEqual(['Question 30', ...ALL.map((m) => m.title)]);
    // Each page is read after the last row of the page before.
    expect(list.mock.calls.map((call) => call[3])).toEqual([null, 'Q-16', 'Q-6']);
    expect(screen.queryByRole('button', { name: /show more|さらに表示/i })).toBeNull();
  });

  it('keeps the rows read when the next page fails, and a retry reads on', async () => {
    let fail = true;
    const list = vi.fn(async (_p: string, _k: string, limit: number, cursor: string | null) => {
      if (cursor !== null && fail) {
        fail = false;
        throw new Error('offline');
      }
      return pageAt(limit, cursor);
    });
    setup({ list, setAside: vi.fn() } as unknown as SettledApi);
    const alert = await screen.findByRole('alert');
    expect(titles()).toHaveLength(10);
    // A failed read is not asked again by itself.
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(list).toHaveBeenCalledTimes(2);
    fireEvent.click(alert.querySelector('button') as HTMLButtonElement);
    await screen.findByTestId('message-list-end');
    expect(titles()).toHaveLength(25);
  });

  it('reads no page past the first while its tab is not shown', async () => {
    const list = vi.fn(async (_p: string, _k: string, limit: number, cursor: string | null) =>
      pageAt(limit, cursor),
    );
    setup({ list, setAside: vi.fn() } as unknown as SettledApi, { active: false });
    await waitFor(() => expect(titles()).toHaveLength(10));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(list).toHaveBeenCalledTimes(1);
  });
});
