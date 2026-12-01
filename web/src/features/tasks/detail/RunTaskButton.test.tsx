import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '../../../shared/api/contracts';
import { useState } from 'react';
import { type BoardRun, RunTaskButton, runOutcomeNote } from './RunTaskButton';
import { RunLogHost } from './RunLogHost';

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
  isPlanningDefault: false,
  isExecutionDefault: false,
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
  anchorTaskId: null,
  mode: 'subagents',
  modeReason: null,
  ...run,
});

function stubEpic(run: Record<string, unknown>, started?: Record<string, unknown>) {
  const fetcher = vi.fn(async (url: string, init?: RequestInit) => {
    const path = String(url);
    if (path.endsWith('/epics/E-1/run')) {
      if (init?.method === 'POST') {
        return started === undefined
          ? Response.json({ error: 'No agent can run this epic.' }, { status: 409 })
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
    const fetcher = stubEpic({}, { state: 'running', anchorTaskId: 8, currentTaskId: 7 });
    render(<RunTaskButton projectId="p1" task={epicTask} />);
    const button = (await screen.findByRole('button', { name: 'Run epic' })) as HTMLButtonElement;
    expect(button.className).toContain('w-[8.5rem]');
    fireEvent.click(button);
    // The log of the epic's run opens: the log of its parent session's card (#8).
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    expect(fetcher.mock.calls.some((c) => String(c[0]).includes('/tasks/8/run'))).toBe(true);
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
    const fetcher = stubEpic({}, { state: 'running', anchorTaskId: 8, currentTaskId: 7 });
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
      [{ state: 'running', anchorTaskId: 8, currentTaskId: 7 }, epicTask],
      [{ state: 'stopped', anchorTaskId: 8 }, epicTask],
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

  it('stays hidden while the agents load, and when the task has no agent', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    );
    const { unmount } = render(<RunTaskButton projectId="p1" task={task} />);
    expect(screen.queryByRole('button')).toBeNull();
    unmount();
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
      widths.add(button.className.split(' ').find((c) => c.startsWith('w-')) ?? '');
      unmount();
    }
    expect([...widths]).toEqual(['w-[8.5rem]']);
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

  it('hands the log to its host and closes the card detail that held the button', async () => {
    stubRun({ state: 'running', workId: 3 });
    // The host: the card detail holds the button; the log is hosted beside it, so it outlives the detail.
    function Host() {
      const [detailOpen, setDetailOpen] = useState(true);
      return (
        <RunLogHost kind="dialog" onOpen={() => setDetailOpen(false)}>
          {detailOpen ? (
            <aside aria-label="Card detail">
              <RunTaskButton projectId="p1" task={{ ...task, title: 'Fix it' } as TaskSummary} />
            </aside>
          ) : null}
        </RunLogHost>
      );
    }
    render(<Host />);
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    expect(screen.queryByRole('complementary', { name: 'Card detail' })).toBeNull();
    fireEvent.click(await screen.findByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Run log' })).toBeNull());
    // Closing the log does not bring the detail back.
    expect(screen.queryByRole('complementary', { name: 'Card detail' })).toBeNull();
  });

  it('opens the log of a card that never ran, without starting anything', async () => {
    const fetcher = stubRun({});
    render(<RunTaskButton projectId="p1" task={task} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Execution log' }));
    expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
    expect(
      fetcher.mock.calls.some(
        (c) => ((c as unknown[])[1] as RequestInit | undefined)?.method === 'POST',
      ),
    ).toBe(false);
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
