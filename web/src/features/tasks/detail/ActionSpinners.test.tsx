import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '@/shared/api/contracts';
import { DataCore } from '@/shared/data/core';
import { DataProvider } from '@/shared/data/react';
import '@/shared/i18n';
import { ChatComposer } from '../runlog/ChatComposer';
import { BacklogBanner } from './BacklogBanner';
import { DetailPanel } from './DetailPanel';

afterEach(cleanup);

function deferred<T = null>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

const ARCHIVED_TASK = {
  id: 12,
  title: 'Archived work',
  taskStatus: 'done',
  assignee: 'ai',
  agentStatus: 'done',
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

describe('task detail and run log action spinners', () => {
  it('shows a spinner on BacklogBanner while busy and keeps its label', () => {
    const { rerender } = render(<BacklogBanner busy={false} onSend={vi.fn()} />);
    const bannerBtn = screen.getByRole('button', { name: 'Send to Todo' }) as HTMLButtonElement;
    expect(bannerBtn.querySelector('.spinner-ui__icon')).toBeNull();
    rerender(<BacklogBanner busy onSend={vi.fn()} />);
    expect(bannerBtn.disabled).toBe(true);
    expect(bannerBtn.getAttribute('aria-busy')).toBe('true');
    expect(bannerBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
  });

  it('shows a spinner on the PC archived task Restore button only when restoring', () => {
    const core = makeCore();
    const { rerender } = render(
      <DataProvider adapter={{} as never} core={core}>
        <DetailPanel
          projectId={PROJECT}
          task={ARCHIVED_TASK}
          archived
          operationSaving={false}
          restoreSaving={false}
          onRestore={vi.fn()}
          onRemove={vi.fn(async () => true)}
          onClose={vi.fn()}
        />
      </DataProvider>,
    );
    const restoreBtn = screen.getByRole('button', { name: 'Restore' }) as HTMLButtonElement;
    expect(restoreBtn.querySelector('.spinner-ui__icon')).toBeNull();

    rerender(
      <DataProvider adapter={{} as never} core={core}>
        <DetailPanel
          projectId={PROJECT}
          task={ARCHIVED_TASK}
          archived
          operationSaving
          restoreSaving
          onRestore={vi.fn()}
          onRemove={vi.fn(async () => true)}
          onClose={vi.fn()}
        />
      </DataProvider>,
    );
    expect(restoreBtn.disabled).toBe(true);
    expect(restoreBtn.getAttribute('aria-busy')).toBe('true');
    expect(restoreBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
  });

  it('shows a spinner on the run log Stop button while stopping, blocks double submit, and recovers on failure', async () => {
    const pending = deferred<string | null>();
    const onStop = vi.fn(() => pending.promise);
    render(
      <ChatComposer
        projectId="p1"
        taskId={4}
        mode="live"
        disabledReason={null}
        working
        onSend={vi.fn(async () => {})}
        onStop={onStop}
      />,
    );
    const stop = screen.getByRole('button', { name: 'Stop the run' }) as HTMLButtonElement;
    fireEvent.click(stop);
    fireEvent.click(stop);
    expect(onStop).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(stop.disabled).toBe(true);
      expect(stop.getAttribute('aria-busy')).toBe('true');
      expect(stop.querySelector('.spinner-ui__icon')).not.toBeNull();
    });
    pending.resolve('Could not stop');
    expect((await screen.findByRole('alert')).textContent).toBe('Could not stop');
    expect(stop.disabled).toBe(false);
    expect(stop.getAttribute('aria-busy')).toBeNull();
    expect(stop.querySelector('.spinner-ui__icon')).toBeNull();
  });
});
