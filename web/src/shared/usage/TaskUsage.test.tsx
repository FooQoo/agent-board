import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { i18n } from '../i18n';
import { EpicUsageView } from './EpicUsage';
import { TaskUsageView } from './TaskUsage';
import type { EpicUsage, TaskUsage, Usage } from './types';

afterEach(cleanup);
beforeEach(async () => {
  await i18n.changeLanguage('en');
});

const usage = (overrides: Partial<Usage> = {}): Usage => ({
  tokens: { input: 8000, output: 2000, cacheRead: 2300, cacheWrite: 100, thought: 0, total: 12400 },
  costs: [{ amount: 0.42, currency: 'USD' }],
  recordedAttempts: 1,
  unrecordedAttempts: 0,
  ...overrides,
});
const ready = <T,>(data: T) => ({ status: 'ready' as const, data, refreshFailed: false });

describe('TaskUsageView', () => {
  const data: TaskUsage = {
    usage: usage({ recordedAttempts: 1, unrecordedAttempts: 1 }),
    runs: [
      { run: 1, workId: 1, startedAt: '2026-11-20T01:00:00Z', usage: usage() },
      { run: 2, workId: 2, startedAt: '2026-11-21T01:00:00Z', usage: null },
    ],
  };

  it('shows the total, its split, the note, and each run with Not recorded for a null one', () => {
    render(<TaskUsageView state={ready(data)} />);
    const section = screen.getByRole('region', { name: 'Usage' });
    expect(section.textContent).toContain('12.4K tokens · $0.42');
    expect(section.textContent).toContain(
      'Input 8K · Output 2K · Cache read 2.3K · Cache write 100',
    );
    expect(section.textContent).toContain('Usage was not recorded for 1 of 2 runs.');
    expect(screen.getByText('Run #1').parentElement?.textContent).toContain('12.4K tokens');
    expect(screen.getByText('Run #2').parentElement?.textContent).toContain('Not recorded');
  });

  it('writes the Japanese labels', async () => {
    await i18n.changeLanguage('ja');
    render(<TaskUsageView state={ready(data)} />);
    const section = screen.getByRole('region', { name: '使用量' });
    expect(section.textContent).toContain('合計');
    expect(section.textContent).toContain('1.2万 トークン');
    expect(section.textContent).toContain('キャッシュ読み込み');
    expect(screen.getByText('実行 #2').parentElement?.textContent).toContain('記録なし');
  });

  it('draws nothing for a card that never ran', () => {
    const { container } = render(<TaskUsageView state={ready({ usage: null, runs: [] })} />);
    expect(container.textContent).toBe('');
  });

  it('says Not recorded for a card whose runs all reported nothing', () => {
    const none: TaskUsage = {
      usage: null,
      runs: [{ run: 1, workId: 1, startedAt: '2026-11-20T01:00:00Z', usage: null }],
    };
    render(<TaskUsageView state={ready(none)} />);
    expect(screen.getAllByText('Not recorded').length).toBeGreaterThan(0);
  });

  it('offers a retry when the usage could not be read', () => {
    render(<TaskUsageView state={{ status: 'error' }} onRetry={() => {}} />);
    expect(screen.getByRole('alert').textContent).toContain('could not be read');
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy();
  });
});

describe('EpicUsageView', () => {
  it('shows the total with the cards and the epic run', () => {
    const data: EpicUsage = { total: usage(), cards: usage(), run: usage(), cardCount: 3 };
    render(<EpicUsageView state={ready(data)} />);
    expect(screen.getByText('Cards (3)')).toBeTruthy();
    expect(screen.getByText('Epic run')).toBeTruthy();
  });

  it('draws nothing when the epic has no usage', () => {
    const data: EpicUsage = { total: null, cards: null, run: null, cardCount: 2 };
    const { container } = render(<EpicUsageView state={ready(data)} />);
    expect(container.textContent).toBe('');
  });
});
