import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { i18n } from '@/shared/i18n';
import { BOARD, NOW, OTHER_WAITING, PROJECT } from '../fixtures';
import { LampBoard } from './LampBoard';
import { LampScreen } from './LampScreen';

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  void i18n.changeLanguage('en');
});

describe('LampBoard', () => {
  it('shows each chat with its state, reason, times, and subagents', () => {
    render(<LampBoard sessions={BOARD.sessions} now={NOW} variant="desktop" loaded />);
    const waiting = screen.getByText('Fix the checkout page').closest('.lamp-card');
    expect(waiting?.getAttribute('data-state')).toBe('waiting');
    expect(waiting?.textContent).toContain('Waiting for you');
    expect(waiting?.textContent).toContain('Allow Bash?');
    expect(waiting?.textContent).toContain('2m ago');
    expect(waiting?.textContent).toContain('Total 14m');
    const working = screen.getByText('Port the status board').closest('.lamp-card');
    expect(working?.textContent).toContain('3 subagents running (Explore×2, Plan)');
    expect(working?.textContent).toContain('Total 18m');
    // Without a name, the folder is the big text.
    expect(screen.getByText('docs-site')).toBeTruthy();
    // Two tools on the board: each card says which one.
    expect(screen.getAllByText('Codex').length).toBeGreaterThan(0);
    const aged = screen.getByText('Rename the settings keys').closest('.lamp-card');
    expect(aged?.classList.contains('lamp-card--aged')).toBe(true);
    expect(waiting?.classList.contains('lamp-card--aged')).toBe(false);
  });

  it('says so when there is no chat, in the page language', async () => {
    await act(async () => {
      await i18n.changeLanguage('ja');
    });
    render(<LampBoard sessions={[]} now={NOW} variant="phone" loaded />);
    expect(screen.getByText('セッションはありません')).toBeTruthy();
  });

  it('puts the chats of the project on screen first, without a separate section', () => {
    render(
      <LampBoard
        sessions={[OTHER_WAITING, ...BOARD.sessions]}
        now={NOW}
        variant="desktop"
        loaded
        project={PROJECT}
      />,
    );
    const names = [...document.querySelectorAll('.lamp-card__title')].map((el) => el.textContent);
    expect(names[0]).toBe('Fix the checkout page');
    expect(names.indexOf('Draft the blog post')).toBeGreaterThan(0);
  });

  it('orders by the wait alone when no project is on screen', () => {
    render(
      <LampBoard
        sessions={[OTHER_WAITING, ...BOARD.sessions]}
        now={NOW}
        variant="desktop"
        loaded
      />,
    );
    // The other project's chat has waited longest.
    const names = [...document.querySelectorAll('.lamp-card__title')].map((el) => el.textContent);
    expect(names[0]).toBe('Draft the blog post');
  });

  it('hides a card on this device and shows the hidden cards again', () => {
    vi.useFakeTimers();
    render(<LampBoard sessions={BOARD.sessions} now={NOW} variant="desktop" loaded />);
    fireEvent.click(
      screen.getByRole('button', { name: 'Hide until something changes: Fix the checkout page' }),
    );
    act(() => {
      vi.advanceTimersByTime(300);
    });
    expect(screen.queryByText('Fix the checkout page')).toBeNull();
    expect(window.localStorage.getItem('agboard.lamp.hidden')).toContain('waiting@');
    fireEvent.click(screen.getByRole('button', { name: 'Show 1 hidden' }));
    expect(screen.getByText('Fix the checkout page')).toBeTruthy();
    expect(screen.queryByRole('button', { name: /hidden/ })).toBeNull();
  });

  it('brings a hidden card back when its chat changes state', () => {
    vi.useFakeTimers();
    const view = render(<LampBoard sessions={BOARD.sessions} now={NOW} variant="desktop" loaded />);
    fireEvent.click(
      screen.getByRole('button', { name: 'Hide until something changes: Fix the checkout page' }),
    );
    act(() => {
      vi.advanceTimersByTime(300);
    });
    const moved = BOARD.sessions.map((s) =>
      s.title === 'Fix the checkout page' ? { ...s, state: 'done' as const, since: NOW } : s,
    );
    view.rerender(<LampBoard sessions={moved} now={NOW} variant="desktop" loaded />);
    expect(screen.getByText('Fix the checkout page')).toBeTruthy();
  });
});

class FakeEventSource {
  static last: FakeEventSource | null = null;
  onopen: (() => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: (() => void) | null = null;
  closed = false;
  constructor(public url: string) {
    FakeEventSource.last = this;
  }
  close() {
    this.closed = true;
  }
}

describe('LampScreen', () => {
  it('reads the sessions, then follows the live feed', async () => {
    const fetcher = vi.fn(async (_path: string) =>
      Response.json({ now: NOW, sessions: [BOARD.sessions[1]] }),
    );
    vi.stubGlobal('fetch', fetcher);
    vi.stubGlobal('EventSource', FakeEventSource);
    const view = render(<LampScreen variant="desktop" />);
    await act(async () => {});
    expect(fetcher.mock.calls[0]?.[0]).toBe('/api/lamp/sessions');
    expect(screen.getByText('Fix the checkout page')).toBeTruthy();
    const source = FakeEventSource.last;
    expect(source?.url).toBe('/api/lamp/stream');
    act(() => {
      source?.onmessage?.(
        new MessageEvent('message', { data: JSON.stringify({ now: NOW, sessions: [] }) }),
      );
    });
    expect(screen.getByText('No sessions')).toBeTruthy();
    view.unmount();
    expect(source?.closed).toBe(true);
  });
});
