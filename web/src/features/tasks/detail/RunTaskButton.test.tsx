import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '../../../shared/api/contracts';
import { type BoardRun, RunTaskButton, runOutcomeNote } from './RunTaskButton';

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
  role: '',
  tool,
  isDefault: false,
  archivedAt: null,
  connection: null,
});

function stubAgents(agents: ReturnType<typeof agent>[]) {
  const fetcher = vi.fn(async () => Response.json({ agents }));
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
}

describe('RunTaskButton', () => {
  it('shows Run now when the task agent has a tool', async () => {
    stubAgents([agent('A-1', null), agent('A-2', 'claude-code')]);
    render(<RunTaskButton projectId="p1" task={task} />);
    expect(await screen.findByRole('button', { name: 'Run now' })).toBeTruthy();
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

  it('is disabled while the task has queued or running work', async () => {
    stubRun({ state: 'queued', workId: 3 });
    const { unmount } = render(<RunTaskButton projectId="p1" task={task} />);
    const queued = (await screen.findByRole('button', { name: 'Queued' })) as HTMLButtonElement;
    expect(queued.disabled).toBe(true);
    unmount();
    stubRun({ state: 'running', workId: 3 });
    render(<RunTaskButton projectId="p1" task={task} />);
    const running = (await screen.findByRole('button', { name: 'Running…' })) as HTMLButtonElement;
    expect(running.disabled).toBe(true);
  });

  it('shows why a finished run stopped and allows running again', async () => {
    stubRun({ state: 'ended', workId: 3, exitCode: 0, deniedTools: ['Bash'] });
    render(<RunTaskButton projectId="p1" task={task} />);
    expect(await screen.findByRole('status')).toHaveProperty(
      'textContent',
      'Stopped waiting for approval (Bash was denied)',
    );
    expect((screen.getByRole('button', { name: 'Run now' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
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
