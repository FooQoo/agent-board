import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AskAiSheet } from '../../src/features/messages/ask/AskAi';
import { SettingsDialog } from '../../src/features/settings/ui/SettingsDialog';
import type { MessageDetail, MessagesApi } from '../../src/features/messages/center/model/messages';
import { MonitorView } from '../../src/pages/monitor/View';
import { createMonitorFixture, createMonitorFixtureProps } from '../../src/pages/monitor/mock';
import { createMonitorFixtureAdapter } from '../../src/pages/monitor/mock-adapter';
import type { Message } from '../../src/shared/data/api/contracts';
import { DataProvider } from '../../src/shared/data/react';
import { selectLocale } from '../../src/shared/i18n';
import { resetModalSwitch } from '../../src/shared/lib/modals/modalSwitch';
import type { HeaderSettings } from '../../src/shared/ui/app-header/Header';

function stubRunLogApis() {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      const path = String(url);
      if (path.endsWith('/agents')) {
        return Response.json({
          agents: [
            {
              id: 'A-1',
              name: 'Coder',
              roles: { planning: true, execution: true },
              tool: 'codex',
              maxSessions: 3,
              archivedAt: null,
              connection: null,
            },
          ],
        });
      }
      if (path.endsWith('/notes')) return Response.json({ notes: [] });
      if (path.includes('/run-log')) {
        return Response.json({
          workId: 3,
          events: [],
          omittedBefore: 0,
          earlierRuns: 0,
          live: true,
          end: null,
        });
      }
      if (path.includes('/epics/') && path.endsWith('/run')) {
        return Response.json({
          state: 'running',
          stop: null,
          currentTaskId: 1,
          remainingTaskIds: [1],
          agentId: 'A-1',
          hasRun: true,
        });
      }
      if (path.includes('/run')) {
        return Response.json({
          state: 'running',
          workId: 3,
          endedAt: null,
          exitCode: null,
          deniedTools: [],
        });
      }
      return Response.json({});
    }),
  );
  vi.stubGlobal(
    'EventSource',
    class FakeEventSource {
      addEventListener() {}
      close() {}
    },
  );
}

beforeEach(() => {
  selectLocale('en');
  resetModalSwitch();
  stubRunLogApis();
  window.history.replaceState(null, '', '/');
});

afterEach(() => {
  cleanup();
  resetModalSwitch();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

const REQUEST_MESSAGE: Message = {
  id: 'REQ-9',
  type: 'request',
  from: 'human',
  to: 'ai',
  turn: 'ai',
  title: 'Plan phone drawer switching',
  createdAt: '2026-10-12T00:00:00.000Z',
  tasks: [],
  epicId: null,
};

const stubMessagesApi: MessagesApi = {
  read: async (_projectId: string, id: string): Promise<MessageDetail> => ({
    id,
    type: 'request',
    body: 'Plan phone drawer switching.',
    choices: [],
    recommendedChoiceId: null,
    status: 'open',
    referencedBy: [],
    planning: {
      state: 'planning',
      hasRun: true,
      cards: [],
      epicId: null,
      endedAt: null,
      failure: null,
      reason: null,
    },
  }),
  answer: async () => undefined,
  withdraw: async () => undefined,
};

const settingsSlot: HeaderSettings = {
  render: ({ open, onOpenChange }) => (
    <SettingsDialog kind="sheet" open={open} onOpenChange={onOpenChange} />
  ),
};

function PhoneScreen() {
  const [asking, setAsking] = useState(false);
  const [state] = useState(() => {
    const fixture = createMonitorFixture();
    const task1 = fixture.tasks.get(1);
    if (task1) {
      task1.summary.assignedAgent = { id: 'A-1', name: 'Coder' };
    }
    const summaryTask1 = fixture.summary.tasks.find((task) => task.id === 1);
    if (summaryTask1) {
      summaryTask1.assignedAgent = { id: 'A-1', name: 'Coder' };
    }
    const adapter = createMonitorFixtureAdapter(fixture);
    const props = createMonitorFixtureProps(fixture);
    return { adapter, props, projectId: fixture.projectId };
  });
  return (
    <DataProvider adapter={state.adapter}>
      <MonitorView
        {...state.props}
        projectId={state.projectId}
        messages={[REQUEST_MESSAGE]}
        messagesApi={stubMessagesApi}
        asking={asking}
        onAsk={() => setAsking(true)}
        settings={settingsSlot}
      />
      {asking ? <AskAiSheet projectId={state.projectId} onClose={() => setAsking(false)} /> : null}
    </DataProvider>
  );
}

const bar = () => screen.getByRole('navigation', { name: 'Main navigation', hidden: true });
const navItem = (name: string | RegExp) =>
  within(bar()).getByRole('button', { name, hidden: true });
const tapNav = (name: string | RegExp) =>
  userEvent.setup({ pointerEventsCheck: 0 }).click(navItem(name));

describe('phone drawer and run log switching', () => {
  it('closes the card, epic, and request run log sheets when switching from the bottom bar and lets them reopen', async () => {
    render(<PhoneScreen />);

    // Open card detail drawer (card 1 belongs to epic MOB-1), then open its run log sheet.
    await userEvent.click(screen.getByRole('button', { name: 'Todo work item 1' }));
    const detail = await screen.findByRole('dialog');
    await userEvent.click(await within(detail).findByRole('button', { name: 'Execution log' }));

    // The run log replaces the detail drawer cleanly.
    await screen.findByRole('dialog', { name: 'Run log' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);

    // Tapping Messages closes the run log and opens Messages alone.
    await tapNav(/^Messages/);
    const messages = await screen.findByRole('dialog', { name: 'Messages' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Run log' })).toBeNull();

    // Opening a request run log from Messages closes Messages.
    await userEvent.click(within(messages).getByRole('tab', { name: /^Your requests/ }));
    await userEvent.click(
      within(messages).getByRole('button', { name: /Plan phone drawer switching/ }),
    );
    await userEvent.click(
      await within(messages).findByRole('button', { name: "Open the agent's log" }),
    );
    await screen.findByRole('dialog', { name: 'Run log' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Messages' })).toBeNull();

    // Tapping Ask AI closes the request run log and opens Ask AI alone.
    await tapNav('Ask AI');
    await screen.findByRole('dialog', { name: 'Ask AI' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Run log' })).toBeNull();

    // Tapping Settings closes Ask AI and opens Settings alone; opening Color theme closes Settings.
    await tapNav('Settings');
    const settings = await screen.findByRole('dialog', { name: 'Settings' });
    await userEvent.click(within(settings).getByRole('button', { name: 'Change' }));
    await screen.findByRole('dialog', { name: 'Color theme' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Settings' })).toBeNull();

    // Tapping Board closes Color theme and returns directly to the board without reopening Settings.
    await tapNav(/^Board/);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(navItem(/^Board/).getAttribute('aria-current')).toBe('page');

    // Reopening the card detail, switching to its Epic tab, and opening the epic run log closes the detail drawer.
    await userEvent.click(screen.getByRole('button', { name: 'Todo work item 1' }));
    const detailAgain = await screen.findByRole('dialog');
    await userEvent.click(within(detailAgain).getByRole('tab', { name: 'Epic' }));
    await userEvent.click(
      await within(detailAgain).findByRole('button', { name: 'Execution log' }),
    );
    await screen.findByRole('dialog', { name: 'Run log' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);

    // Closing the epic run log returns directly to the board without reopening the detail drawer.
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });
});
