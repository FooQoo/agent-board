import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SendConfirm } from '../../src/features/backlog/SendConfirm';
import { AskAiDialog } from '../../src/features/messages/ask/AskAiDialog';
import { SettingsDialog } from '../../src/features/settings/ui/SettingsDialog';
import { BulkArchiveDialog } from '../../src/features/tasks/archive/BulkArchiveDialog';
import { RunLogHost } from '../../src/features/runs/RunLogHost';
import { useOpenRunLog } from '../../src/shared/lib/run-log/openRunLog';
import { MessagesSurface } from '../../src/features/messages/center/MessagesSurface';
import type { MessageDetail, MessagesApi } from '../../src/features/messages/center/model/messages';
import type { Message } from '../../src/shared/data/api/contracts';
import { selectLocale } from '../../src/shared/i18n';
import { resetModalSwitch, switchModal } from '../../src/shared/lib/modals/modalSwitch';
import { makeTask, PROJECT_A } from '../fixtures';

const REQUEST_MESSAGE: Message = {
  id: 'REQ-1',
  type: 'request',
  from: 'human',
  to: 'ai',
  turn: 'ai',
  title: 'Plan the modal switching epic',
  createdAt: '2026-10-12T00:00:00.000Z',
  tasks: [],
  epicId: null,
};

const SAMPLE_TASK = makeTask({ id: 42, title: 'Card run task', taskStatus: 'done' });

const stubMessagesApi: MessagesApi = {
  read: async (_projectId: string, id: string): Promise<MessageDetail> => ({
    id,
    type: 'request',
    body: 'Plan the modal switching epic.',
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

function stubRunLogApis() {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      const path = String(url);
      if (path.endsWith('/agents')) return Response.json({ agents: [] });
      if (path.endsWith('/notes')) return Response.json({ notes: [] });
      if (path.includes('/run-log')) {
        return Response.json({
          workId: 1,
          events: [],
          omittedBefore: 0,
          earlierRuns: 0,
          live: true,
          end: null,
        });
      }
      if (path.includes('/run')) {
        return Response.json({
          state: 'running',
          workId: 1,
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
});

afterEach(() => {
  cleanup();
  resetModalSwitch();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

function PcSwitchHarness({
  onConfirmSend,
  onConfirmArchive,
}: {
  onConfirmSend?: () => Promise<void>;
  onConfirmArchive?: () => Promise<void>;
}) {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [askOpen, setAskOpen] = useState(false);
  const [messagesOpen, setMessagesOpen] = useState(false);
  const [sendOpen, setSendOpen] = useState(false);
  const [archiveOpen, setArchiveOpen] = useState(false);

  return (
    <RunLogHost kind="dialog" projectId={PROJECT_A.id}>
      <HarnessButtons
        onOpenSettings={() => switchModal(() => setSettingsOpen(true))}
        onOpenAsk={() => switchModal(() => setAskOpen(true))}
        onOpenMessages={() => switchModal(() => setMessagesOpen(true))}
        onOpenSend={() => switchModal(() => setSendOpen(true))}
        onOpenArchive={() => switchModal(() => setArchiveOpen(true))}
      />
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
      {askOpen ? (
        <AskAiDialog onSubmit={async () => undefined} onClose={() => setAskOpen(false)} />
      ) : null}
      {messagesOpen ? (
        <MessagesSurface
          kind="dialog"
          projectId={PROJECT_A.id}
          messages={[REQUEST_MESSAGE]}
          target={{ tab: 'fromYou', openId: 'REQ-1' }}
          api={stubMessagesApi}
          onChanged={() => undefined}
          onClose={() => setMessagesOpen(false)}
        />
      ) : null}
      {sendOpen ? (
        <SendConfirm
          kind="dialog"
          count={2}
          warned={[SAMPLE_TASK]}
          busy={false}
          onCancel={() => setSendOpen(false)}
          onConfirm={() => {
            void (onConfirmSend?.() ?? Promise.resolve()).then(() => setSendOpen(false));
          }}
        />
      ) : null}
      {archiveOpen ? (
        <BulkArchiveDialog
          projectName={PROJECT_A.name}
          targets={[SAMPLE_TASK]}
          saving={false}
          onCancel={() => setArchiveOpen(false)}
          onConfirm={async () => {
            await onConfirmArchive?.();
            setArchiveOpen(false);
          }}
        />
      ) : null}
    </RunLogHost>
  );
}

function HarnessButtons({
  onOpenSettings,
  onOpenAsk,
  onOpenMessages,
  onOpenSend,
  onOpenArchive,
}: {
  onOpenSettings: () => void;
  onOpenAsk: () => void;
  onOpenMessages: () => void;
  onOpenSend: () => void;
  onOpenArchive: () => void;
}) {
  const openRunLog = useOpenRunLog();
  return (
    <header>
      <button
        type="button"
        onClick={() =>
          openRunLog?.({
            kind: 'task',
            projectId: PROJECT_A.id,
            taskId: 42,
            title: 'Card run task',
          })
        }
      >
        Open card run log
      </button>
      <button
        type="button"
        onClick={() =>
          openRunLog?.({
            kind: 'epic',
            projectId: PROJECT_A.id,
            epicId: 'E-1',
            title: 'Epic run title',
          })
        }
      >
        Open epic run log
      </button>
      <button
        type="button"
        onClick={() =>
          openRunLog?.({
            kind: 'request',
            projectId: PROJECT_A.id,
            requestId: 'REQ-1',
            title: 'Request run title',
          })
        }
      >
        Open request run log
      </button>
      <button type="button" onClick={onOpenSettings}>
        Open settings
      </button>
      <button type="button" onClick={onOpenAsk}>
        Open ask
      </button>
      <button type="button" onClick={onOpenMessages}>
        Open messages
      </button>
      <button type="button" onClick={onOpenSend}>
        Open send confirm
      </button>
      <button type="button" onClick={onOpenArchive}>
        Open archive confirm
      </button>
    </header>
  );
}

// Trigger a modal switch without firing a pointerdown outside the active Radix backdrop.
const clickHeader = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name, hidden: true }));
};

describe('PC modal switching', () => {
  it('closes card, epic, and request run logs when another modal opens and allows reopening', async () => {
    render(<PcSwitchHarness />);

    for (const buttonName of [
      'Open card run log',
      'Open epic run log',
      'Open request run log',
    ] as const) {
      await clickHeader(buttonName);
      await screen.findByRole('dialog', { name: 'Run log' });
      expect(screen.getAllByRole('dialog')).toHaveLength(1);

      await clickHeader('Open settings');
      await screen.findByRole('dialog', { name: 'Settings' });
      expect(screen.getAllByRole('dialog')).toHaveLength(1);
      expect(screen.queryByRole('dialog', { name: 'Run log' })).toBeNull();

      await userEvent.keyboard('{Escape}');
      await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
      // Closing Settings never reopens the run log, and focus returns to an operable board button.
      expect(document.activeElement?.tagName).toBe('BUTTON');
    }

    // Reopening a closed run log still works.
    await clickHeader('Open card run log');
    expect(await screen.findByRole('dialog', { name: 'Run log' })).toBeTruthy();
  });

  it('closes Messages when opening a request run log and does not reopen Messages on close', async () => {
    render(<PcSwitchHarness />);

    await clickHeader('Open messages');
    const messages = await screen.findByRole('dialog', { name: 'Messages' });
    await userEvent.click(
      await within(messages).findByRole('button', { name: "Open the agent's log" }),
    );

    await screen.findByRole('dialog', { name: 'Run log' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Messages' })).toBeNull();

    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.queryByRole('dialog', { name: 'Messages' })).toBeNull();
    expect(document.activeElement?.tagName).toBe('BUTTON');
  });

  it('closes the previous modal for standalone confirmations and runs confirm or cancel cleanly', async () => {
    const onConfirmSend = vi.fn(async () => undefined);
    const onConfirmArchive = vi.fn(async () => undefined);
    render(<PcSwitchHarness onConfirmSend={onConfirmSend} onConfirmArchive={onConfirmArchive} />);

    // Cancel path from run log -> SendConfirm.
    await clickHeader('Open card run log');
    await screen.findByRole('dialog', { name: 'Run log' });

    await clickHeader('Open send confirm');
    const sendDialog = await screen.findByRole('dialog', { name: /Send to Todo/ });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Run log' })).toBeNull();
    await userEvent.click(within(sendDialog).getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(onConfirmSend).not.toHaveBeenCalled();

    // Confirm path from Settings -> BulkArchiveDialog.
    await clickHeader('Open settings');
    await screen.findByRole('dialog', { name: 'Settings' });

    await clickHeader('Open archive confirm');
    const archiveDialog = await screen.findByRole('dialog', { name: /Archive/ });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Settings' })).toBeNull();
    await userEvent.click(within(archiveDialog).getByRole('button', { name: /^Archive / }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(onConfirmArchive).toHaveBeenCalledTimes(1);
    expect(document.activeElement?.tagName).toBe('BUTTON');
  });

  it('protects unsaved Ask AI input when switching to another modal', async () => {
    render(<PcSwitchHarness />);

    await clickHeader('Open ask');
    const ask = await screen.findByRole('dialog', { name: 'Ask AI' });
    await userEvent.type(within(ask).getByRole('textbox'), 'Draft request text');

    // Switching opens DiscardConfirm alone instead of silently dropping the text.
    await clickHeader('Open settings');
    const confirm = await screen.findByRole('dialog', { name: 'Discard changes?' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Settings' })).toBeNull();

    // Keep editing restores Ask AI with the typed text intact.
    await userEvent.click(within(confirm).getByRole('button', { name: 'Keep editing' }));
    const kept = await screen.findByRole('dialog', { name: 'Ask AI' });
    expect((within(kept).getByRole('textbox') as HTMLTextAreaElement).value).toBe(
      'Draft request text',
    );

    // Discard and close finishes the switch to Settings.
    await clickHeader('Open settings');
    const confirmAgain = await screen.findByRole('dialog', { name: 'Discard changes?' });
    await userEvent.click(within(confirmAgain).getByRole('button', { name: 'Discard and close' }));
    await screen.findByRole('dialog', { name: 'Settings' });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Ask AI' })).toBeNull();
  });
});
