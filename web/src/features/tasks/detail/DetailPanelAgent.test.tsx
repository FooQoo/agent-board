import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '@/shared/model/types';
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

describe('DetailPanel of a task an agent works on', () => {
  it('shows the agent and keeps the archive button enabled', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    );
    render(panel(makeCore(), TASK));
    expect(document.querySelector('.card-agent')?.getAttribute('title')).toBe('Parser agent');
    const archive = screen.getByRole('button', { name: 'Archive task' }) as HTMLButtonElement;
    expect(archive.disabled).toBe(false);
  });
});
