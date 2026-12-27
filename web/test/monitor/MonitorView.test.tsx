import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { selectLocale } from '../../src/shared/i18n';
import { MonitorView } from '../../src/pages/monitor/View';
import type {
  MonitorTask,
  MonitorFreshness,
  MonitorViewProps,
} from '../../src/pages/monitor/contracts';
import { PROJECT_A, makeTask } from '../fixtures';
import { renderWithData as render } from './support';
import { lampMockHandlers } from '../../src/app/development/mocks/handlers';
import { mswServer } from '../support/msw';

beforeEach(() => {
  selectLocale('en');
  mswServer.use(...lampMockHandlers());
});

const freshness: MonitorFreshness = {
  state: 'fresh',
  lastFetchedAt: '2026-10-12T00:00:00Z',
  snapshotProblems: [],
};

function item(task: MonitorTask['task']): MonitorTask {
  return { projectId: PROJECT_A.id, projectName: PROJECT_A.name, task };
}

function props(overrides: Partial<MonitorViewProps> = {}): MonitorViewProps {
  return {
    summary: { backlog: 0, todo: 1, doing: 2, done: 1 },
    backlog: [],
    todo: [
      item(
        makeTask({
          id: 1,
          title: 'Todo decision',
          taskStatus: 'todo',
          awaitingAnswer: true,
          pendingReason: 'Should the draft include both approaches?',
          pendingRequestId: 'request-1',
          openQuestionIds: ['Q-1'],
          pendingChoices: [
            { id: 'a', label: 'Include both' },
            { id: 'b', label: 'Choose one' },
          ],
          draft: 'human',
        }),
      ),
    ],
    doing: [
      item(
        makeTask({
          id: 2,
          title: 'Doing running',
          taskStatus: 'doing',
          agentStatus: 'running',
        }),
      ),
      item(
        makeTask({
          id: 4,
          title: 'Doing decision',
          taskStatus: 'doing',
          awaitingAnswer: true,
          pendingReason: 'Should the implementation use the shared form?',
          pendingRequestId: 'request-4',
          openQuestionIds: ['Q-4'],
          pendingChoices: [{ id: 'shared', label: 'Use the shared form' }],
        }),
      ),
    ],
    done: [item(makeTask({ id: 3, title: 'Done', taskStatus: 'done' }))],
    freshness,
    onRefresh: () => undefined,
    ...overrides,
  };
}

/** The view as the page gives it. */
function Connected({ view = props() }: { view?: MonitorViewProps }) {
  return <MonitorView {...view} projectId={PROJECT_A.id} />;
}

const todoCard = () => screen.getByRole('article', { name: /Todo decision/ });
const bar = () => screen.getByRole('navigation', { name: 'Main navigation' });

describe('remote access lanes and task actions', () => {
  it('counts tasks once by taskStatus and keeps run state inline', () => {
    render(<Connected />);

    expect(screen.getAllByRole('tab').map((tab) => tab.getAttribute('aria-label'))).toEqual([
      'Backlog 0',
      'Todo 1',
      'Doing 2',
      'Done 1',
    ]);
    expect(screen.getAllByRole('article')).toHaveLength(4);
    expect(screen.queryByRole('heading', { name: /Awaiting answer|Running/ })).toBeNull();
    expect(screen.getAllByText('Awaiting answer')).toHaveLength(2);
    // Questions are answered on the agent side: a card shows why it waits, with no answer button.
    expect(screen.queryByRole('button', { name: 'Answer the question' })).toBeNull();
    expect(
      within(screen.getByRole('article', { name: /Doing decision/ })).queryByText(
        'Should the implementation use the shared form?',
      ),
    ).toBeTruthy();
    expect(screen.getByText('Running')).toBeTruthy();
  });

  it('opens the body drawer from a card that waits for an answer', async () => {
    render(<Connected />);

    const title = screen.getByRole('button', { name: 'Todo decision' }) as HTMLButtonElement;
    expect(title.disabled).toBe(false);
    // The reason the task waits is shown on the card; the answer is given on the agent side.
    expect(within(todoCard()).getByText('Should the draft include both approaches?')).toBeTruthy();
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Send' })).toBeNull();
    await userEvent.click(title);
    const dialog = screen.getByRole('dialog');
    expect(within(dialog).getByRole('heading', { name: 'Todo decision' })).toBeTruthy();
    expect(within(dialog).getByRole('tab', { name: 'Body' }).getAttribute('aria-selected')).toBe(
      'true',
    );
  });

  it('reports title and epic-label actions as distinct drawer tabs', async () => {
    const onOpenDetail = vi.fn();
    const target = item(
      makeTask({
        id: 4,
        title: 'Linked task',
        epic: { id: 'MOB-1', name: 'Mobile interaction', color: '#4466aa' },
      }),
    );
    const user = userEvent.setup();
    render(<MonitorView {...props({ todo: [target], doing: [], done: [], onOpenDetail })} />);

    await user.click(screen.getByRole('button', { name: 'Linked task' }));
    expect(onOpenDetail).toHaveBeenLastCalledWith(target, 'description');
    await user.click(
      within(screen.getByRole('dialog')).getByRole('button', { name: 'Close details' }),
    );
    await user.click(screen.getByRole('button', { name: 'MOB-1' }));
    expect(onOpenDetail).toHaveBeenLastCalledWith(target, 'epic');
    expect(onOpenDetail).toHaveBeenCalledTimes(2);
    expect(
      within(screen.getByRole('dialog'))
        .getByRole('tab', { name: 'Epic' })
        .getAttribute('aria-selected'),
    ).toBe('true');
  });
});

describe('the bottom bar', () => {
  it('holds Board, Lamp, Archive and Settings, and nothing for messages', () => {
    const { container } = render(<Connected />);
    const items = within(bar()).getAllByRole('button');
    expect(items.map((item) => item.textContent)).toEqual(['Board', 'Lamp', 'Archive', 'Settings']);
    expect(screen.queryByRole('region', { name: 'Messages' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Ask AI' })).toBeNull();
    expect(container.querySelector('.header__settings')).toBeNull();
  });

  it('shows the Lamp screen in place of the lanes, and Board brings the lanes back', async () => {
    const user = userEvent.setup();
    render(<Connected />);
    await user.click(within(bar()).getByRole('button', { name: 'Lamp' }));
    expect(screen.getByRole('region', { name: 'Lamp' })).toBeTruthy();
    expect(screen.queryAllByRole('tab')).toHaveLength(0);
    expect(within(bar()).getByRole('button', { name: 'Lamp' }).getAttribute('aria-current')).toBe(
      'page',
    );
    await user.click(within(bar()).getByRole('button', { name: 'Board' }));
    expect(screen.queryByRole('region', { name: 'Lamp' })).toBeNull();
    expect(screen.getAllByRole('tab')).toHaveLength(4);
  });

  it('opens settings from the bar, and dims Archive while the archive cannot be read', async () => {
    const user = userEvent.setup();
    render(<Connected />);
    // Without writes the archive list cannot be opened, so the item cannot be tapped.
    expect(
      (within(bar()).getByRole('button', { name: 'Archived tasks' }) as HTMLButtonElement).disabled,
    ).toBe(true);
    await user.click(within(bar()).getByRole('button', { name: 'Settings' }));
    expect(await screen.findByRole('dialog', { name: 'Settings' })).toBeTruthy();
  });
});
