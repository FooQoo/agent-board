import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '../../../shared/api/contracts';
import { RunTaskButton } from './RunTaskButton';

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
});
