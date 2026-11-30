import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '../../../shared/api/contracts';
import { TaskAgentRun } from './TaskAgentRun';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const task = {
  id: 7,
  title: 'Fix it',
  assignee: 'ai',
  assignedAgent: { id: 'A-2', name: 'Coder' },
  taskStatus: 'todo',
  draft: null,
} as unknown as TaskSummary;

describe('TaskAgentRun', () => {
  it('puts the assigned agent to the left of the run button', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string) =>
        String(url).endsWith('/tasks/7/run')
          ? Response.json({
              state: 'none',
              workId: null,
              endedAt: null,
              exitCode: null,
              deniedTools: [],
            })
          : Response.json({
              agents: [
                {
                  id: 'A-2',
                  name: 'Coder',
                  roles: { planning: false, execution: true },
                  tool: 'claude-code',
                  maxSessions: 3,
                  isPlanningDefault: false,
                  isExecutionDefault: false,
                  archivedAt: null,
                  connection: null,
                },
              ],
            }),
      ),
    );
    render(<TaskAgentRun projectId="p1" task={task} />);
    const run = await screen.findByRole('button', { name: 'Execution log' });
    const agent = screen.getByText('Coder');
    expect(agent.compareDocumentPosition(run) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(agent.closest('.task-agent-run')).toBe(run.closest('.task-agent-run'));
  });
});
