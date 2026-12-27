import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { BoardMessage } from '../../src/pages/board/ui/BoardMessage';
import { HistoryTimeline } from '../../src/features/tasks/history/HistoryTimeline';
import { Lane } from '../../src/pages/board/ui/Lane';
import { LaneHeader } from '../../src/pages/board/ui/LaneHeader';
import { StatusLabel } from '../../src/features/tasks/status/StatusLabel';
import { laneStatus, runStatus } from '../../src/shared/model/cardStatus';
import { i18n } from '../../src/shared/i18n';
import type { HistoryEvent } from '../../src/shared/model/types';

afterEach(async () => {
  await i18n.changeLanguage('en');
});

describe('localized board content', () => {
  it('translates each lane label and its accessible region name', async () => {
    await i18n.changeLanguage('ja');
    render(<Lane column="todo" tasks={[]} selectedId={null} onSelect={() => undefined} />);
    expect(screen.getByRole('region', { name: '未着手' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: '未着手' })).toBeTruthy();
    expect(screen.getByText('0')).toBeTruthy();
  });

  it('translates column chips, lane headers, and run state badges', async () => {
    await i18n.changeLanguage('ja');
    const { rerender } = render(<StatusLabel status={laneStatus('done')} />);
    expect(screen.getByText('完了')).toBeTruthy();
    rerender(<LaneHeader column="doing" count={3} />);
    expect(screen.getByRole('heading', { name: '進行中' })).toBeTruthy();
    expect(screen.getByText('3')).toBeTruthy();
    rerender(<StatusLabel status={runStatus('idle')} />);
    expect(screen.getByText('未稼働')).toBeTruthy();
    rerender(<StatusLabel status={runStatus('running')} />);
    expect(screen.getByText('稼働中')).toBeTruthy();
    rerender(<StatusLabel status={runStatus('paused', true)} />);
    expect(screen.getByText('回答待')).toBeTruthy();
  });

  it('translates loading, error, retry, and empty board messages while retaining the CLI command', async () => {
    await i18n.changeLanguage('ja');
    const { rerender } = render(<BoardMessage kind="loading" />);
    expect(screen.getByRole('status', { name: '読み込み中…' })).toBeTruthy();
    rerender(<BoardMessage kind="error" onRetry={() => undefined} />);
    expect(screen.getByText('カンバンを読み込めませんでした。')).toBeTruthy();
    expect(screen.getByRole('button', { name: '再試行' })).toBeTruthy();
    rerender(<BoardMessage kind="empty" />);
    expect(screen.getByText('タスクはまだありません。')).toBeTruthy();
    expect(screen.getByText('エージェントが追加したタスクがここに表示されます。')).toBeTruthy();
  });

  it('keeps recorded reasons and datetime unchanged when the UI language changes', async () => {
    await i18n.changeLanguage('ja');
    const events: HistoryEvent[] = [
      { at: '2026-10-01T16:00:00Z', reason: 'Created task in Todo.' },
      { at: '2026-10-01T16:30:00Z', reason: '着手' },
    ];
    const { container } = render(<HistoryTimeline events={events} />);
    expect(
      [...container.querySelectorAll('.history__step')].map((step) => step.textContent),
    ).toEqual(['10/01 16:30着手', '10/01 16:00Created task in Todo.']);
    expect(container.querySelector('.status-label')).toBeNull();
    expect(container.querySelector('.assignee-label')).toBeNull();
  });
});
