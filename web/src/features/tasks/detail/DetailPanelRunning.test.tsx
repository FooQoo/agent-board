import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '@/shared/api/contracts';
import { DataCore } from '@/shared/data/core';
import { DataProvider } from '@/shared/data/react';
import '@/shared/i18n';
import { DetailPanel } from './DetailPanel';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

const TASK = {
  id: 9,
  title: 'Parser notes',
  taskStatus: 'doing',
  assignee: 'ai',
  assignedAgent: { id: 'A-2', name: 'Parser agent' },
  agentStatus: 'running',
  draft: null,
  epic: null,
  acceptance: { done: 0, total: 0 },
  acceptanceError: false,
} as unknown as TaskSummary;

function makeCore(): DataCore {
  return new DataCore({
    adapter: {
      summary: () => new Promise(() => {}),
      detail: () => new Promise(() => {}),
      streamDetail: () => new Promise(() => {}),
      events: () => () => {},
    } as never,
  });
}

function panel(core: DataCore, task: TaskSummary) {
  return (
    <DataProvider adapter={{} as never} core={core}>
      <DetailPanel
        projectId={PROJECT}
        task={task}
        operationSaving={false}
        onRemove={vi.fn(async () => true)}
        onClose={vi.fn()}
      />
    </DataProvider>
  );
}

describe('DetailPanel while an agent is working', () => {
  it('disables the agent and archive buttons while running and enables them once the run ends', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    );
    const core = makeCore();
    const { rerender } = render(panel(core, TASK));
    const agent = screen.getByRole('button', { name: /Parser agent/ }) as HTMLButtonElement;
    const archive = screen.getByRole('button', { name: 'Archive task' }) as HTMLButtonElement;
    expect(agent.disabled).toBe(true);
    expect(agent.title).toBe("Can't change this while an agent is working.");
    expect(archive.disabled).toBe(true);
    expect(archive.title).toBe("Can't change this while an agent is working.");

    rerender(panel(core, { ...TASK, agentStatus: 'idle' } as TaskSummary));
    expect(agent.disabled).toBe(false);
    expect(agent.title).toBe('');
    expect(archive.disabled).toBe(false);
    expect(archive.title).toBe('Archive task');
  });
});
