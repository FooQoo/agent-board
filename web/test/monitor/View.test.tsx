import { act, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { selectLocale } from '../../src/shared/i18n';
import { MonitorView } from '../../src/pages/monitor/View';
import type { MonitorViewProps } from '../../src/pages/monitor/contracts';
import { makeTask, PROJECT_A } from '../fixtures';

function props(): MonitorViewProps {
  const item = (id: number, taskStatus: 'todo' | 'doing' | 'done') => ({
    projectId: PROJECT_A.id,
    projectName: PROJECT_A.name,
    task: makeTask({
      id,
      taskStatus,
    }),
  });
  return {
    summary: { backlog: 0, todo: 1, doing: 3, done: 1 },
    backlog: [],
    todo: [item(1, 'todo')],
    doing: [item(2, 'doing'), item(4, 'doing'), item(5, 'doing')],
    done: [item(3, 'done')],
    freshness: {
      state: 'fresh',
      lastFetchedAt: '2026-10-11T00:00:00Z',
      snapshotProblems: [],
    },
    onRefresh: vi.fn(),
  };
}

/** The view as the page gives it. */
function Connected() {
  return <MonitorView {...props()} projectId="p" />;
}

describe('MonitorView', () => {
  beforeEach(() => selectLocale('en'));
  it('lists each task once in its Todo, Doing, or Done lane', () => {
    const { container } = render(<Connected />);
    expect(container.querySelector('header.header')).toBeTruthy();
    const tabs = screen.getAllByRole('tab').map((tab) => tab.getAttribute('aria-label'));
    expect(tabs).toEqual(['Backlog 0', 'Todo 1', 'Doing 3', 'Done 1']);
    expect(screen.getAllByRole('article', { name: /^#4 / })).toHaveLength(1);
    // The section names the lane, so no card carries a state label.
    const doingTask = screen.getByRole('article', { name: /^#4 Doing Task/ });
    expect(doingTask.querySelector('.status-label')).toBeNull();
    const todoTask = screen.getByRole('article', { name: /^#1 Todo Task/ });
    expect(todoTask.querySelector('.status-label')).toBeNull();
    // Every card shows who owns it, as on the PC board.
    expect(within(todoTask).getByRole('img', { name: 'AI' })).toBeTruthy();

    const doneTask = screen.getByRole('article', { name: /^#3 Done / });
    expect(doneTask.querySelector('.status-label')).toBeNull();
    expect(
      (
        within(doneTask).getByRole('button', {
          name: 'Task 3',
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false);
    expect(screen.queryByRole('dialog')).toBeNull();
    // The bar's Archive item is the only archive control in view; nothing deletes or edits.
    expect(
      screen.getAllByRole('button', { name: /Archive|Delete|Edit/ }).map((b) => b.textContent),
    ).toEqual(['Archive']);
  });

  it('changes lane tab and card labels with the locale', () => {
    render(<MonitorView {...props()} />);
    const tabs = {
      en: ['Backlog 0', 'Todo 1', 'Doing 3', 'Done 1'],
      ja: ['バックログ 0件', '未着手 1件', '進行中 3件', '完了 1件'],
    };
    for (const locale of ['en', 'ja', 'en'] as const) {
      act(() => {
        selectLocale(locale);
      });
      expect(screen.getAllByRole('tab').map((tab) => tab.getAttribute('aria-label'))).toEqual(
        tabs[locale],
      );
      const lane = locale === 'ja' ? '進行中' : 'Doing';
      expect(screen.getByRole('article', { name: new RegExp(`^#2 ${lane} `) })).toBeTruthy();
    }
  });
});
