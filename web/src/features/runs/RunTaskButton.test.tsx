import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '../../shared/model/types';
import type { EpicRun } from './epicRun';
import { useState } from 'react';
import { type BoardRun, RunTaskButton, runOutcomeNote } from './RunTaskButton';
import { RunLogHost } from './RunLogHost';
import { useExclusiveModal } from '../../shared/lib/modals/useExclusiveModal';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const task = {
  id: 7,
  assignee: 'ai',
  assignedAgent: { id: 'A-2', name: 'Coder' },
  taskStatus: 'todo',
  draft: null,
} as unknown as TaskSummary;

const agent = (id: string, tool: 'codex' | 'claude-code' | null) => ({
  id,
  name: id,
  roles: { planning: false, execution: true },
  tool,
  maxSessions: 3,
  archivedAt: null,
  connection: null,
});

function stubAgents(agents: ReturnType<typeof agent>[]) {
  const fetcher = vi.fn(async () => Response.json({ agents }));
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
}

const epicRun = (run: Record<string, unknown>) => ({
  state: 'idle',
  stop: null,
  currentTaskId: null,
  remainingTaskIds: [7, 8],
  agentId: 'A-2',
  hasRun: false,
  ...run,
});

function stubEpic(
  run: Record<string, unknown>,
  started?: Record<string, unknown>,
  cardRun: Record<string, unknown> = {},
) {
  const fetcher = vi.fn(async (url: string, init?: RequestInit) => {
    const path = String(url);
    if (path.endsWith('/epics/E-1/run')) {
      if (init?.method === 'POST') {
        return started === undefined
          ? Response.json(
              {
                error: {
                  code: 'conflict',
                  message: 'the request was refused.',
                  reason: 'No agent can run this epic.',
                },
              },
              { status: 409 },
            )
          : Response.json(epicRun(started), { status: 202 });
      }
      return Response.json(epicRun(run));
    }
    if (/\/tasks\/\d+\/run$/.test(path)) {
      return Response.json({
        state: 'none',
        workId: null,
        endedAt: null,
        exitCode: null,
        deniedTools: [],
        ...cardRun,
      });
    }
    return Response.json({ agents: [agent('A-2', 'claude-code')] });
  });
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
}

const epicTask = {
  ...task,
  epic: { id: 'E-1', name: 'Epic one', color: '#336699' },
} as unknown as TaskSummary;

describe('RunTaskButton on a card of an epic', () => {
  it('is Run epic on the first card of an epic that never ran, and starts the whole epic', async () => {
    const fetcher = stubEpic({}, { state: 'running', hasRun: true, currentTaskId: 7 });
    render(<RunTaskButton projectId="p1" task={epicTask} />);
    const button = (await screen.findByRole('button', { name: 'Run epic' })) as HTMLButtonElement;
    expect(button.className).toContain('detail-btn');
    fireEvent.click(button);
    // The log of the epic's run opens: the epic's own, whichever card started it.
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    expect(fetcher.mock.calls.some((c) => String(c[0]).includes('/epics/E-1/run/log'))).toBe(true);
    expect(screen.getByRole('button', { name: 'Execution log', hidden: true })).toBeTruthy();
    const posts = fetcher.mock.calls.filter(
      (c) => ((c as unknown[])[1] as RequestInit | undefined)?.method === 'POST',
    );
    expect(posts.map((c) => String(c[0]))).toEqual(['/api/projects/p1/epics/E-1/run']);
  });

  it('says why the epic cannot start and keeps Run epic disabled', async () => {
    stubEpic({
      agentId: null,
      stop: { kind: 'no_agent', taskId: null, message: 'This epic has no agent.' },
    });
    render(<RunTaskButton projectId="p1" task={epicTask} />);
    const button = (await screen.findByRole('button', { name: 'Run epic' })) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(screen.getByRole('status').textContent).not.toBe('');
  });

  it('is Run epic on every card of the epic that is not done, not only the first', async () => {
    const fetcher = stubEpic({}, { state: 'running', hasRun: true, currentTaskId: 7 });
    render(<RunTaskButton projectId="p1" task={{ ...epicTask, id: 8 } as TaskSummary} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Run epic' }));
    await waitFor(() =>
      expect(
        fetcher.mock.calls.some(
          (c) =>
            String(c[0]) === '/api/projects/p1/epics/E-1/run' &&
            ((c as unknown[])[1] as RequestInit | undefined)?.method === 'POST',
        ),
      ).toBe(true),
    );
  });

  it('stays the log button while the epic runs, after it stopped, and on cards not in its list', async () => {
    for (const [run, card] of [
      [{ state: 'running', hasRun: true, currentTaskId: 7 }, epicTask],
      [{ state: 'stopped', hasRun: true }, epicTask],
      [{}, { ...epicTask, id: 9 }],
    ] as [Record<string, unknown>, TaskSummary][]) {
      const fetcher = stubEpic(run);
      const { unmount } = render(<RunTaskButton projectId="p1" task={card} />);
      await waitFor(() =>
        expect(fetcher.mock.calls.some((c) => String(c[0]).endsWith('/epics/E-1/run'))).toBe(true),
      );
      await new Promise((resolve) => setTimeout(resolve, 20));
      expect(screen.getByRole('button', { name: 'Execution log' })).toBeTruthy();
      expect(screen.queryByRole('button', { name: 'Run epic' })).toBeNull();
      unmount();
    }
  });

  it('shows the shared spinner on Run epic while waiting, blocks double submit, and recovers on failure', async () => {
    let accept: (response: Response) => void = () => {};
    let attempt = 0;
    const fetcher = vi.fn(async (url: string, init?: RequestInit) => {
      const path = String(url);
      if (path.endsWith('/epics/E-1/run') && init?.method === 'POST') {
        attempt += 1;
        return new Promise<Response>((resolve) => {
          accept = resolve;
        });
      }
      if (path.endsWith('/epics/E-1/run')) {
        return Response.json({
          epicId: 'E-1',
          state: 'idle',
          hasRun: false,
          agentId: 'A-2',
          currentTaskId: null,
          remainingTaskIds: [7, 8],
          completedTaskIds: [],
          stop: null,
        });
      }
      if (path.endsWith('/tasks/7/run')) {
        return Response.json({
          state: 'none',
          workId: null,
          endedAt: null,
          exitCode: null,
          deniedTools: [],
        });
      }
      return Response.json({ agents: [agent('A-2', 'claude-code')] });
    });
    vi.stubGlobal('fetch', fetcher);
    render(<RunTaskButton projectId="p1" task={epicTask} compact />);
    const button = (await screen.findByRole('button', { name: 'Run epic' })) as HTMLButtonElement;
    fireEvent.click(button);
    fireEvent.click(button);
    expect(attempt).toBe(1);
    await waitFor(() => {
      expect(button.disabled).toBe(true);
      expect(button.getAttribute('aria-busy')).toBe('true');
      expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
      expect(button.textContent).toContain('Run epic');
    });
    accept(Response.json({ error: { reason: 'Agent offline' } }, { status: 409 }));
    expect((await screen.findByRole('alert')).textContent).toBe('Agent offline');
    expect(button.disabled).toBe(false);
    expect(button.getAttribute('aria-busy')).toBeNull();
    expect(button.querySelector('.spinner-ui__icon')).toBeNull();
  });

  it("opens the epic's log, not the card's, whether or not the epic has run", async () => {
    for (const [run, card] of [
      [{ state: 'stopped', hasRun: true }, epicTask],
      [{}, { ...epicTask, id: 9 }],
    ] as [Record<string, unknown>, TaskSummary][]) {
      const fetcher = stubEpic(run);
      const { unmount } = render(<RunTaskButton projectId="p1" task={card} />);
      fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
      expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
      const logs = fetcher.mock.calls.map((c) => String(c[0])).filter((u) => u.includes('/log'));
      expect(logs.some((u) => u.includes('/epics/E-1/run/log'))).toBe(true);
      expect(logs.some((u) => /\/tasks\/\d+\/run\/log/.test(u))).toBe(false);
      unmount();
    }
  });

  it("opens the card's own log, not Run epic, when a person had the card run alone", async () => {
    for (const run of [{}, { state: 'stopped', hasRun: true }]) {
      const fetcher = stubEpic(run, undefined, {
        state: 'ended',
        workId: 5,
        exitCode: 1,
        savedSession: true,
        forced: true,
      });
      const { unmount } = render(<RunTaskButton projectId="p1" task={epicTask} />);
      fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
      expect(screen.queryByRole('button', { name: 'Run epic' })).toBeNull();
      expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
      const logs = fetcher.mock.calls.map((c) => String(c[0])).filter((u) => u.includes('/log'));
      expect(logs.some((u) => u.includes('/tasks/7/run/log'))).toBe(true);
      expect(logs.some((u) => u.includes('/epics/E-1/run/log'))).toBe(false);
      unmount();
    }
  });

  it("opens the card's own log, not Run epic, while the card runs alone in an epic that never ran", async () => {
    for (const state of ['queued', 'running']) {
      const fetcher = stubEpic({}, undefined, { state, workId: 5 });
      const { unmount } = render(<RunTaskButton projectId="p1" task={epicTask} />);
      fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
      expect(screen.queryByRole('button', { name: 'Run epic' })).toBeNull();
      expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
      const logs = fetcher.mock.calls.map((c) => String(c[0])).filter((u) => u.includes('/log'));
      expect(logs.some((u) => u.includes('/tasks/7/run/log'))).toBe(true);
      expect(logs.some((u) => u.includes('/epics/E-1/run/log'))).toBe(false);
      unmount();
    }
  });

  it("keeps the epic's log while the epic runs, even with the card's own run active", async () => {
    const fetcher = stubEpic({ state: 'running', hasRun: true, currentTaskId: 7 }, undefined, {
      state: 'running',
      workId: 5,
    });
    render(<RunTaskButton projectId="p1" task={epicTask} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    const logs = fetcher.mock.calls.map((c) => String(c[0])).filter((u) => u.includes('/log'));
    expect(logs.some((u) => u.includes('/epics/E-1/run/log'))).toBe(true);
    expect(logs.some((u) => /\/tasks\/\d+\/run\/log/.test(u))).toBe(false);
  });
});

describe('RunTaskButton on a card of the BUG or ENHANCEMENT epic', () => {
  it('is Run now and starts only the card, on a desktop and on a phone, even after the epic ran', async () => {
    for (const id of ['BUG', 'ENHANCEMENT']) {
      for (const compact of [false, true]) {
        // The epic has run as a whole before; the card still runs on its own.
        const fetcher = stubEpic({ state: 'stopped', hasRun: true });
        const card = { ...task, epic: { id, name: id, color: '#336699' } } as TaskSummary;
        const { unmount } = render(<RunTaskButton projectId="p1" task={card} compact={compact} />);
        fireEvent.click(await screen.findByRole('button', { name: 'Run now' }));
        await waitFor(() =>
          expect(
            fetcher.mock.calls
              .filter((c) => ((c as unknown[])[1] as RequestInit | undefined)?.method === 'POST')
              .map((c) => String(c[0])),
          ).toEqual(['/api/projects/p1/tasks/7/run']),
        );
        expect(fetcher.mock.calls.some((c) => String(c[0]).includes('/epics/'))).toBe(false);
        unmount();
      }
    }
  });

  it('opens the log of the card, not of its epic', async () => {
    const fetcher = vi.fn(async (url: string) => {
      const path = String(url);
      if (path.endsWith('/tasks/7/run')) {
        return Response.json({
          state: 'ended',
          workId: 3,
          endedAt: 1,
          exitCode: 1,
          deniedTools: [],
        });
      }
      return Response.json({ agents: [agent('A-2', 'claude-code')] });
    });
    vi.stubGlobal('fetch', fetcher);
    const card = {
      ...task,
      taskStatus: 'doing',
      waitingFor: undefined,
      epic: { id: 'BUG', name: 'Bug', color: '#336699' },
    } as TaskSummary;
    render(<RunTaskButton projectId="p1" task={card} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    const logs = fetcher.mock.calls.map((c) => String(c[0])).filter((u) => u.includes('/log'));
    expect(logs.some((u) => u.includes('/tasks/7/run/log'))).toBe(true);
    expect(logs.some((u) => u.includes('/epics/'))).toBe(false);
  });
});

describe('RunTaskButton', () => {
  it('shows the Execution log button when the task agent has a tool', async () => {
    stubAgents([agent('A-1', null), agent('A-2', 'claude-code')]);
    render(<RunTaskButton projectId="p1" task={task} />);
    expect(await screen.findByRole('button', { name: 'Execution log' })).toBeTruthy();
  });

  it('keeps the log of a card that waits for its turn open to it and says why', async () => {
    stubAgents([agent('A-2', 'claude-code')]);
    render(<RunTaskButton projectId="p1" task={{ ...task, waitingFor: 6 } as TaskSummary} />);
    const button = (await screen.findByRole('button', {
      name: 'Execution log',
    })) as HTMLButtonElement;
    expect(button.disabled).toBe(false);
    expect(button.title).toBe('Waiting for its turn: after #6');
  });

  it('stays hidden when the task agent has no tool', async () => {
    const fetcher = stubAgents([agent('A-1', 'codex'), agent('A-2', null)]);
    render(<RunTaskButton projectId="p1" task={task} />);
    await waitFor(() => expect(fetcher).toHaveBeenCalled());
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('holds its place with a disabled Loading button while the agents load', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    );
    for (const compact of [false, true]) {
      const { unmount } = render(<RunTaskButton projectId="p1" task={task} compact={compact} />);
      const button = screen.getByRole('button', { name: 'Loading…' }) as HTMLButtonElement;
      expect(button.disabled).toBe(true);
      // The Button's own S size, with no fixed width.
      expect(button.className).not.toMatch(/(^| )w-\[/);
      unmount();
    }
  });

  it('keeps Loading until the run is read, and until the epic run is read on a card of an epic', async () => {
    for (const card of [task, epicTask]) {
      const fetcher = vi.fn((url: string) =>
        String(url).includes('/run')
          ? new Promise<Response>(() => {})
          : Promise.resolve(Response.json({ agents: [agent('A-2', 'claude-code')] })),
      );
      vi.stubGlobal('fetch', fetcher);
      const { unmount } = render(<RunTaskButton projectId="p1" task={card} />);
      await waitFor(() =>
        expect(fetcher.mock.calls.some((c) => String(c[0]).includes('/run'))).toBe(true),
      );
      expect(screen.getByRole('button', { name: 'Loading…' })).toBeTruthy();
      unmount();
    }
  });

  it('stays hidden when the task has no agent', () => {
    const fetcher = stubAgents([agent('A-2', 'codex')]);
    render(<RunTaskButton projectId="p1" task={{ ...task, assignedAgent: undefined }} />);
    expect(screen.queryByRole('button')).toBeNull();
    expect(fetcher).not.toHaveBeenCalled();
  });

  function stubRun(run: Partial<BoardRun>) {
    const fetcher = vi.fn(async (url: string) =>
      String(url).endsWith('/tasks/7/run')
        ? Response.json({
            state: 'none',
            workId: null,
            endedAt: null,
            exitCode: null,
            deniedTools: [],
            ...run,
          })
        : Response.json({ agents: [agent('A-2', 'claude-code')] }),
    );
    vi.stubGlobal('fetch', fetcher);
    return fetcher;
  }

  it('says Execution log in every state and stays enabled', async () => {
    const widths = new Set<string>();
    for (const run of [
      {},
      { state: 'queued' },
      { state: 'running' },
      { state: 'ended', exitCode: 1 },
    ] as Partial<BoardRun>[]) {
      stubRun({ workId: 3, ...run });
      const { unmount } = render(<RunTaskButton projectId="p1" task={task} />);
      const button = (await screen.findByRole('button', {
        name: 'Execution log',
      })) as HTMLButtonElement;
      expect(button.disabled).toBe(false);
      widths.add(button.className.split(' ').find((c) => c.startsWith('w-[')) ?? '');
      unmount();
    }
    expect([...widths]).toEqual(['']);
  });

  it('opens the run log from a running run and stops it from there', async () => {
    let state: BoardRun['state'] = 'running';
    const fetcher = vi.fn(async (url: string, init?: RequestInit) => {
      const path = String(url);
      if (path.endsWith('/tasks/7/run/stop')) {
        expect(init?.method).toBe('POST');
        state = 'ended';
        return Response.json({ stopped: true });
      }
      if (path.includes('/tasks/7/run/log')) {
        return new Response(
          new ReadableStream({
            start(controller) {
              controller.enqueue(
                new TextEncoder().encode(
                  'event: snapshot\ndata: {"workId":3,"events":[],"nextSeq":0,"live":true}\n\n',
                ),
              );
            },
          }),
        );
      }
      if (path.endsWith('/tasks/7/run')) {
        return Response.json({
          state,
          workId: 3,
          endedAt: null,
          exitCode: null,
          deniedTools: [],
        });
      }
      return Response.json({ agents: [agent('A-2', 'claude-code')] });
    });
    vi.stubGlobal('fetch', fetcher);
    render(<RunTaskButton projectId="p1" task={{ ...task, title: 'Fix it' } as TaskSummary} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    fireEvent.click(await screen.findByRole('button', { name: 'Stop the run' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Run log' })).toBeNull());
  });

  it('hands the log to its host and keeps the PC card detail open behind it', async () => {
    stubRun({ state: 'running', workId: 3 });
    // The PC host: the card detail panel holds the button and is not a modal, so the log opens above it.
    render(
      <RunLogHost kind="dialog">
        <aside aria-label="Card detail">
          <RunTaskButton projectId="p1" task={{ ...task, title: 'Fix it' } as TaskSummary} />
        </aside>
      </RunLogHost>,
    );
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    expect(screen.getByRole('complementary', { name: 'Card detail', hidden: true })).toBeTruthy();
    fireEvent.click(await screen.findByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Run log' })).toBeNull());
    // Closing the log returns to the same card detail.
    expect(screen.getByRole('complementary', { name: 'Card detail' })).toBeTruthy();
  });

  it('closes the phone detail drawer when the log opens, and does not reopen it', async () => {
    stubRun({ state: 'running', workId: 3 });
    // The phone detail is a drawer that takes the exclusive modal slot, as the shared Drawer does.
    function DetailDrawer({ onClose }: { onClose: () => void }) {
      useExclusiveModal(true, { onClose });
      return (
        <aside aria-label="Card detail">
          <RunTaskButton projectId="p1" task={{ ...task, title: 'Fix it' } as TaskSummary} />
        </aside>
      );
    }
    function Host() {
      const [detailOpen, setDetailOpen] = useState(true);
      return (
        <RunLogHost kind="sheet">
          {detailOpen ? <DetailDrawer onClose={() => setDetailOpen(false)} /> : null}
        </RunLogHost>
      );
    }
    render(<Host />);
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    expect(screen.queryByRole('complementary', { name: 'Card detail', hidden: true })).toBeNull();
    fireEvent.click(await screen.findByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Run log' })).toBeNull());
    expect(screen.queryByRole('complementary', { name: 'Card detail', hidden: true })).toBeNull();
  });

  /** A card outside an epic that never ran; the start answers with `start`. */
  function stubStart(start: () => Promise<Response>) {
    let state: BoardRun['state'] = 'none';
    const fetcher = vi.fn(async (url: string, init?: RequestInit) => {
      const path = String(url);
      if (path.endsWith('/tasks/7/run') && init?.method === 'POST') {
        const response = await start();
        if (response.ok) state = 'queued';
        return response;
      }
      if (path.endsWith('/tasks/7/run')) {
        return Response.json({
          state,
          workId: state === 'none' ? null : 3,
          endedAt: null,
          exitCode: null,
          deniedTools: [],
        });
      }
      return Response.json({ agents: [agent('A-2', 'claude-code')] });
    });
    vi.stubGlobal('fetch', fetcher);
    return fetcher;
  }

  const posts = (fetcher: ReturnType<typeof vi.fn>) =>
    fetcher.mock.calls.filter(
      (c) => ((c as unknown[])[1] as RequestInit | undefined)?.method === 'POST',
    );

  it('is Run now on a card outside an epic that never ran, and starts it once and opens its log', async () => {
    let accept: (response: Response) => void = () => {};
    const fetcher = stubStart(
      () =>
        new Promise<Response>((resolve) => {
          accept = resolve;
        }),
    );
    render(
      <RunLogHost kind="dialog">
        <aside aria-label="Card detail">
          <RunTaskButton projectId="p1" task={{ ...task, title: 'Fix it' } as TaskSummary} />
        </aside>
      </RunLogHost>,
    );
    const button = (await screen.findByRole('button', { name: 'Run now' })) as HTMLButtonElement;
    expect(button.className).toContain('detail-btn');
    fireEvent.click(button);
    fireEvent.click(button);
    await waitFor(() => expect(button.disabled).toBe(true));
    fireEvent.click(button);
    accept(Response.json({ state: 'queued' }, { status: 202 }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    expect(posts(fetcher).map((c) => String(c[0]))).toEqual(['/api/projects/p1/tasks/7/run']);
    expect(screen.getByRole('complementary', { name: 'Card detail', hidden: true })).toBeTruthy();
  });

  it('says why Run now could not start, and lets it be pressed again', async () => {
    const fetcher = stubStart(async () =>
      Response.json(
        {
          error: {
            code: 'conflict',
            message: 'the request was refused.',
            reason: 'The agent is not connected.',
          },
        },
        { status: 409 },
      ),
    );
    for (const compact of [false, true]) {
      const { unmount } = render(<RunTaskButton projectId="p1" task={task} compact={compact} />);
      const button = (await screen.findByRole('button', { name: 'Run now' })) as HTMLButtonElement;
      fireEvent.click(button);
      expect((await screen.findByRole('alert')).textContent).toBe('The agent is not connected.');
      expect(button.disabled).toBe(false);
      expect(screen.queryByRole('heading', { name: 'Run log' })).toBeNull();
      unmount();
    }
    expect(posts(fetcher)).toHaveLength(2);
  });

  it('opens the log instead of starting when the run cannot be read, or the card has a session or waits', async () => {
    for (const [run, card] of [
      [null, task],
      [{ savedSession: true }, task],
      [{ orderBlockedBy: 6 }, task],
      [{}, { ...task, waitingFor: 6 }],
    ] as [Partial<BoardRun> | null, TaskSummary][]) {
      const fetcher =
        run === null
          ? vi.fn(async (url: string) =>
              String(url).endsWith('/tasks/7/run')
                ? Response.json(
                    {
                      error: {
                        code: 'conflict',
                        message: 'the request was refused.',
                        reason: 'down',
                      },
                    },
                    { status: 500 },
                  )
                : Response.json({ agents: [agent('A-2', 'claude-code')] }),
            )
          : stubRun(run);
      vi.stubGlobal('fetch', fetcher);
      const { unmount } = render(<RunTaskButton projectId="p1" task={card} />);
      expect(await screen.findByRole('button', { name: 'Execution log' })).toBeTruthy();
      expect(screen.queryByRole('button', { name: 'Run now' })).toBeNull();
      unmount();
    }
  });

  it('shows why a finished run stopped and keeps the log reachable', async () => {
    stubRun({ state: 'ended', workId: 3, exitCode: 0, deniedTools: ['Bash'] });
    render(<RunTaskButton projectId="p1" task={task} />);
    expect(await screen.findByRole('status')).toHaveProperty(
      'textContent',
      'Stopped waiting for approval (Bash was denied)',
    );
    expect(
      (screen.getByRole('button', { name: 'Execution log' }) as HTMLButtonElement).disabled,
    ).toBe(false);
  });

  it('describes how a run ended', () => {
    const ended: BoardRun = {
      state: 'ended',
      workId: 1,
      endedAt: 1,
      exitCode: 0,
      deniedTools: [],
    };
    expect(runOutcomeNote(ended, false)).toBe('Exited 0 without finishing the task');
    expect(runOutcomeNote({ ...ended, exitCode: 2 }, false)).toBe('Exited with status 2');
    expect(runOutcomeNote({ ...ended, exitCode: null }, false)).toBe('The process was terminated');
    expect(runOutcomeNote({ ...ended, exitCode: 2 }, true)).toBe('終了コード 2 で終了しました');
    expect(runOutcomeNote({ ...ended, state: 'running' }, false)).toBeNull();
  });
});

describe('RunTaskButton on a done card', () => {
  const doneTask = {
    ...task,
    taskStatus: 'done',
    title: 'Shipped work',
  } as unknown as TaskSummary;

  const doneEpicTask = {
    ...epicTask,
    taskStatus: 'done',
    title: 'First card',
  } as unknown as TaskSummary;

  function sseLog(live: boolean, text: string) {
    const encoder = new TextEncoder();
    const events = [{ seq: 1, kind: 'assistant_text', text }];
    const body =
      `event: snapshot\ndata: ${JSON.stringify({ workId: 3, events, nextSeq: 2, live })}\n\n` +
      (live ? '' : 'event: end\ndata: {"exitCode":0,"endedAt":1}\n\n');
    return new Response(
      new ReadableStream({
        start(controller) {
          controller.enqueue(encoder.encode(body));
          if (!live) controller.close();
        },
      }),
    );
  }

  it('shows Execution log and opens it read-only when a done card has a run', async () => {
    const fetcher = vi.fn(async (url: string) => {
      const path = String(url);
      if (path.includes('/tasks/7/run/log')) return sseLog(false, 'All done.');
      if (path.endsWith('/tasks/7/run')) {
        return Response.json({
          state: 'ended',
          workId: 3,
          endedAt: 1,
          exitCode: 0,
          deniedTools: [],
          savedSession: true,
        });
      }
      if (path.endsWith('/notes')) return Response.json({ notes: [] });
      return Response.json({ agents: [] });
    });
    vi.stubGlobal('fetch', fetcher);
    render(
      <RunLogHost kind="dialog">
        <RunTaskButton projectId="p1" task={{ ...doneTask, assignedAgent: undefined }} />
      </RunLogHost>,
    );
    const button = await screen.findByRole('button', { name: 'Execution log' });
    expect(screen.queryByRole('button', { name: 'Run now' })).toBeNull();
    expect(screen.queryByRole('status')).toBeNull();
    fireEvent.click(button);
    expect(await screen.findByText('All done.')).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Resume' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Run' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Stop the run' })).toBeNull();
  });

  it('stays hidden on a done card that has no run', async () => {
    const fetcher = vi.fn(async (url: string) => {
      if (String(url).endsWith('/tasks/7/run')) {
        return Response.json({
          state: 'none',
          workId: null,
          endedAt: null,
          exitCode: null,
          deniedTools: [],
        });
      }
      return Response.json({ agents: [agent('A-2', 'claude-code')] });
    });
    vi.stubGlobal('fetch', fetcher);
    render(<RunTaskButton projectId="p1" task={doneTask} />);
    await waitFor(() =>
      expect(fetcher.mock.calls.some((c) => String(c[0]).endsWith('/tasks/7/run'))).toBe(true),
    );
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('opens the epic log read-only from a done card even while the epic runs, and writable from a doing card', async () => {
    const fetcher = vi.fn(async (url: string) => {
      const path = String(url);
      if (path.includes('/epics/E-1/run/log')) return sseLog(true, 'Working on card 8.');
      if (path.endsWith('/epics/E-1/run/summary')) {
        return Response.json({ state: 'running', savedSession: true, agentId: 'A-2' });
      }
      if (path.endsWith('/epics/E-1/run')) {
        return Response.json(epicRun({ state: 'running', hasRun: true, currentTaskId: 8 }));
      }
      if (/\/tasks\/\d+\/run$/.test(path)) {
        return Response.json({
          state: 'none',
          workId: null,
          endedAt: null,
          exitCode: null,
          deniedTools: [],
        });
      }
      return Response.json({ agents: [agent('A-2', 'claude-code')] });
    });
    vi.stubGlobal('fetch', fetcher);

    const doingEpicTask = {
      ...epicTask,
      id: 8,
      taskStatus: 'doing',
      title: 'Second card',
    } as unknown as TaskSummary;

    function Host() {
      const [selected, setSelected] = useState<'done' | 'doing'>('done');
      return (
        <RunLogHost kind="dialog">
          <button type="button" onClick={() => setSelected('doing')}>
            Switch to doing
          </button>
          <RunTaskButton projectId="p1" task={selected === 'done' ? doneEpicTask : doingEpicTask} />
        </RunLogHost>
      );
    }

    render(<Host />);
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByText('Working on card 8.')).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Stop the run' })).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Run log' })).toBeNull());

    fireEvent.click(screen.getByRole('button', { name: 'Switch to doing' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByText('Working on card 8.')).toBeTruthy();
    const box = (await screen.findByRole('textbox', {
      name: 'Note to the run',
    })) as HTMLTextAreaElement;
    await waitFor(() => expect(box.disabled).toBe(false));
  });

  it('stays hidden on a done card of an epic that never ran', async () => {
    const fetcher = stubEpic({ hasRun: false });
    render(<RunTaskButton projectId="p1" task={doneEpicTask} />);
    await waitFor(() =>
      expect(fetcher.mock.calls.some((c) => String(c[0]).endsWith('/epics/E-1/run'))).toBe(true),
    );
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByRole('button')).toBeNull();
  });
});

describe('RunTaskButton fed by the card detail', () => {
  const noRun: BoardRun = {
    state: 'none',
    workId: null,
    endedAt: null,
    exitCode: null,
    deniedTools: [],
  };

  // The agents are never read for a seed; the run is read again in the background.
  const agentsRead = (fetcher: { mock: { calls: unknown[][] } }) =>
    fetcher.mock.calls.some((c) => String(c[0]).includes('/agents'));

  it('shows at once with no loading button and does not read the agents', () => {
    const fetcher = vi.fn(() => new Promise<Response>(() => {}));
    vi.stubGlobal('fetch', fetcher);
    const seed = {
      hasTool: true,
      run: { ...noRun, workId: 3, state: 'ended' as const },
      epicRun: null,
    };
    render(<RunTaskButton projectId="p1" task={task} seed={seed} />);
    expect(screen.queryByRole('button', { name: 'Loading…' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Execution log' })).toBeTruthy();
    expect(agentsRead(fetcher)).toBe(false);
  });

  it('waits for the detail without reading while the seed is null', () => {
    const fetcher = vi.fn(() => new Promise<Response>(() => {}));
    vi.stubGlobal('fetch', fetcher);
    render(<RunTaskButton projectId="p1" task={task} seed={null} />);
    expect(screen.getByRole('button', { name: 'Loading…' })).toBeTruthy();
    expect(fetcher).not.toHaveBeenCalled();
  });

  it('stays hidden when the detail says the agent has no tool', () => {
    const fetcher = vi.fn(() => new Promise<Response>(() => {}));
    vi.stubGlobal('fetch', fetcher);
    render(
      <RunTaskButton
        projectId="p1"
        task={task}
        seed={{ hasTool: false, run: noRun, epicRun: null }}
      />,
    );
    expect(screen.queryByRole('button')).toBeNull();
    expect(agentsRead(fetcher)).toBe(false);
  });

  it('uses the epic run of the detail on a card of an epic', () => {
    const fetcher = vi.fn(() => new Promise<Response>(() => {}));
    vi.stubGlobal('fetch', fetcher);
    const epic = { ...epicRun({ hasRun: true }), state: 'running' } as unknown as EpicRun;
    render(
      <RunTaskButton
        projectId="p1"
        task={epicTask}
        seed={{ hasTool: true, run: noRun, epicRun: epic }}
      />,
    );
    expect(screen.getByRole('button', { name: 'Execution log' })).toBeTruthy();
    expect(agentsRead(fetcher)).toBe(false);
  });

  it('holds Run epic as Loading until the epic run is read, as the detail may be older', async () => {
    const idle = epicRun({}) as unknown as EpicRun;
    const seed = { hasTool: true, run: noRun, epicRun: idle };
    // The epic started after the detail was read: Run epic never shows.
    stubEpic({ state: 'running', hasRun: true });
    render(<RunTaskButton projectId="p1" task={epicTask} seed={seed} />);
    expect(screen.getByRole('button', { name: 'Loading…' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Run epic' })).toBeNull();
    await screen.findByRole('button', { name: 'Execution log' });
    expect(screen.queryByRole('button', { name: 'Run epic' })).toBeNull();
    cleanup();
    // The epic is still idle: Run epic shows once the read says so.
    stubEpic({});
    render(<RunTaskButton projectId="p1" task={epicTask} seed={seed} />);
    expect(screen.queryByRole('button', { name: 'Run epic' })).toBeNull();
    expect(await screen.findByRole('button', { name: 'Run epic' })).toBeTruthy();
  });

  it('reads the run again in the background and keeps polling a running card that came from the detail', async () => {
    const fetcher = vi.fn(async () => Response.json({ ...noRun, state: 'running', workId: 3 }));
    vi.stubGlobal('fetch', fetcher);
    vi.useFakeTimers();
    try {
      const running = { ...noRun, state: 'running' as const, workId: 3 };
      render(
        <RunTaskButton
          projectId="p1"
          task={task}
          seed={{ hasTool: true, run: running, epicRun: null }}
        />,
      );
      expect(fetcher.mock.calls.length).toBe(1);
      await vi.advanceTimersByTimeAsync(3100);
      expect(fetcher.mock.calls.length).toBeGreaterThanOrEqual(2);
    } finally {
      vi.useRealTimers();
    }
  });
});
