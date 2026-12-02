import { QueryClient } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Message } from '@/shared/data/api/contracts';
import type { DataCore } from '@/shared/data/core';
import { DataProvider } from '@/shared/data/react';
import { HOLD_MS } from '@/shared/lib/gesture/sideSwipe';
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

function setup(
  api: SettledApi,
  {
    active = true,
    open = [] as Message[],
    variant = 'dialog' as 'dialog' | 'sheet',
    onOpen = vi.fn(),
  } = {},
) {
  const core = {
    queryClient: new QueryClient(),
    subscribeChanges: () => () => {},
  } as unknown as DataCore;
  function List() {
    const settled = useSettledMessages(api, PROJECT, 'question');
    return (
      <Rows
        rows={[...open, ...settled.messages]}
        onOpen={onOpen}
        variant={variant}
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
  return { onOpen };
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

  it.each(['dialog', 'sheet'] as const)(
    'holds, swipes left, and dismisses closed and answered-waiting-for-AI questions on %s while keeping unanswered ones openable',
    async (variant) => {
      const aside = new Set<string>();
      const list = vi.fn(async (_p: string, _k: string, limit: number, cursor: string | null) => {
        const remaining = ALL.filter((m) => !aside.has(m.id));
        const from = cursor === null ? 0 : remaining.findIndex((m) => m.id === cursor) + 1;
        const messages = remaining.slice(from, from + limit);
        const more = remaining.length > from + limit;
        return {
          messages,
          nextCursor: more ? (messages.at(-1)?.id ?? null) : null,
          setAside: [...aside],
        };
      });
      const setAside = vi.fn(async (_p: string, id: string) => {
        aside.add(id);
      });
      const unanswered = message(30, { turn: 'human' });
      const waitingAi = message(29, { turn: 'ai' });
      const { onOpen } = setup({ list, setAside } as unknown as SettledApi, {
        variant,
        open: [unanswered, waitingAi],
      });
      await screen.findByText('Question 25');

      // An unanswered question has no swipe container and no trash button, and a click opens it.
      expect(document.querySelector('[data-swipe-card="message-Q-30"]')).toBeNull();
      expect(document.querySelector('[aria-label*="Q-30"]')).toBeNull();
      fireEvent.click(screen.getByText('Question 30'));
      expect(onOpen).toHaveBeenCalledWith(unanswered);

      // An answered question waiting for AI and a closed question share the hold-and-swipe gesture.
      const closedRow = document.querySelector('[data-swipe-card="message-Q-25"]') as HTMLElement;
      expect(closedRow).not.toBeNull();
      expect(closedRow.hasAttribute('data-armed')).toBe(false);
      expect(document.querySelector('[data-swipe-card="message-Q-29"]')).not.toBeNull();

      // Hold arms the row, and pressing outside lets it go.
      fireEvent.pointerDown(closedRow, { isPrimary: true, button: 0, clientX: 200, clientY: 20 });
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, HOLD_MS + 40));
      });
      fireEvent.pointerUp(closedRow, { isPrimary: true, button: 0, clientX: 200, clientY: 20 });
      expect(closedRow.hasAttribute('data-armed')).toBe(true);
      fireEvent.pointerDown(document.body, { isPrimary: true, button: 0, clientX: 0, clientY: 0 });
      expect(closedRow.hasAttribute('data-armed')).toBe(false);

      // Hold again and swipe left to reveal the trash tile, then click the tile to set aside.
      fireEvent.pointerDown(closedRow, { isPrimary: true, button: 0, clientX: 200, clientY: 20 });
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, HOLD_MS + 40));
      });
      fireEvent.pointerMove(closedRow, { isPrimary: true, button: 0, clientX: 140, clientY: 20 });
      fireEvent.pointerMove(closedRow, { isPrimary: true, button: 0, clientX: 80, clientY: 20 });
      fireEvent.pointerUp(closedRow, { isPrimary: true, button: 0, clientX: 80, clientY: 20 });
      expect(closedRow.querySelector('.swipe-card__actions[data-revealed]')).not.toBeNull();
      fireEvent.click(
        within(closedRow).getByRole('button', {
          name: /Remove Q-25 from the list|Q-25 を一覧から外す/,
        }),
      );
      await waitFor(() => expect(screen.queryByText('Question 25')).toBeNull());
      expect(setAside).toHaveBeenCalledWith(PROJECT, 'Q-25');

      // Keyboard trash button removes an answered question waiting for AI without opening it.
      const waitingTrash = screen
        .getAllByRole('button', { name: /Remove Q-29 from the list|Q-29 を一覧から外す/ })
        .find((button) => button.classList.contains('message-item__trash')) as HTMLButtonElement;
      expect(waitingTrash).toBeDefined();
      fireEvent.click(waitingTrash);
      await waitFor(() => expect(setAside).toHaveBeenCalledWith(PROJECT, 'Q-29'));

      // Short click on a closed question opens its detail.
      fireEvent.click(screen.getByText('Question 24'));
      expect(onOpen).toHaveBeenCalledWith(ALL[1]);
    },
  );
});
