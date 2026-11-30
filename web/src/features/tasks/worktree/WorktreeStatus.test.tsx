import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { WorktreeStatus } from './WorktreeStatus';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const task = { id: 7, title: 'Fix it', assignee: 'ai', draft: null } as const;

const ROW = {
  projectId: 'p1',
  taskId: 7,
  path: '/data/worktrees/p1/t7',
  branch: 'rap/t7-fix-it',
  baseRef: 'origin/main',
  baseSha: 'abc',
  mode: 'worktree',
  state: 'ready',
  reason: '',
  retainedUntil: null,
};

function stub(options: {
  row: object | null;
  run?: string;
  inspection?: object | null;
  removeStatus?: number;
}) {
  const fetcher = vi.fn(async (url: string, init?: RequestInit) => {
    const path = String(url);
    if (path.endsWith('/worktree/remove')) {
      return Response.json(
        options.removeStatus === 409
          ? { error: 'the worktree was kept: it has uncommitted changes' }
          : { removed: true },
        { status: options.removeStatus ?? 200 },
      );
    }
    if (path.endsWith('/worktree')) {
      return Response.json({ worktree: options.row, inspection: options.inspection ?? null });
    }
    if (path.endsWith('/run') && !init?.method) {
      return Response.json({
        state: options.run ?? 'none',
        workId: null,
        endedAt: null,
        exitCode: null,
        deniedTools: [],
      });
    }
    return Response.json({}, { status: 404 });
  });
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
}

/** The body of the remove request the component sent, or `null` before it sent one. */
function removeBody(fetcher: ReturnType<typeof stub>): unknown {
  const call = fetcher.mock.calls.find(([url]) => String(url).endsWith('/remove'));
  const init = call?.[1];
  return init === undefined ? null : JSON.parse(String(init.body));
}

describe('WorktreeStatus', () => {
  it('shows the branch, the state, and that the card runs in parallel', async () => {
    stub({ row: ROW });
    render(<WorktreeStatus projectId="p1" task={task} />);
    expect(await screen.findByText('rap/t7-fix-it')).toBeTruthy();
    expect(screen.getByText('Ready')).toBeTruthy();
    expect(screen.getByText(/runs in parallel/)).toBeTruthy();
  });

  it('says a queued run waits for a session slot', async () => {
    stub({ row: null, run: 'queued' });
    render(<WorktreeStatus projectId="p1" task={task} />);
    expect(await screen.findByText('Waiting for a session slot.')).toBeTruthy();
  });

  it('says nothing for a card that never ran, a person card, or a draft', async () => {
    const fetcher = stub({ row: null });
    const { container, rerender } = render(<WorktreeStatus projectId="p1" task={task} />);
    await waitFor(() => expect(fetcher).toHaveBeenCalled());
    expect(container.querySelector('.worktree')).toBeNull();
    rerender(<WorktreeStatus projectId="p1" task={{ ...task, assignee: 'human' } as never} />);
    rerender(<WorktreeStatus projectId="p1" task={{ ...task, draft: {} } as never} />);
    expect(container.querySelector('.worktree')).toBeNull();
  });

  it('lists what would be lost and discards the changes only after the person confirms', async () => {
    const fetcher = stub({
      row: ROW,
      inspection: { changes: ['?? notes.txt'], unpublishedCommits: ['a1b2c3d Add notes'] },
    });
    render(<WorktreeStatus projectId="p1" task={task} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Remove worktree' }));
    const dialog = await screen.findByRole('dialog', { name: 'Remove this worktree?' });
    expect(dialog.textContent).toContain('?? notes.txt');
    expect(dialog.textContent).toContain('a1b2c3d Add notes');
    expect(fetcher.mock.calls.some(([url]) => String(url).endsWith('/remove'))).toBe(false);
    fireEvent.click(screen.getByRole('button', { name: 'Remove it' }));
    await waitFor(() => expect(removeBody(fetcher)).toEqual({ discardChanges: true }));
  });

  it('removes a clean worktree without asking to discard anything', async () => {
    const fetcher = stub({ row: ROW, inspection: { changes: [], unpublishedCommits: [] } });
    render(<WorktreeStatus projectId="p1" task={task} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Remove worktree' }));
    await screen.findByText(/Nothing is lost/);
    fireEvent.click(screen.getByRole('button', { name: 'Remove it' }));
    await waitFor(() => expect(removeBody(fetcher)).toEqual({ discardChanges: false }));
  });

  it('keeps the dialog open and shows the reason when the server refuses', async () => {
    stub({ row: ROW, inspection: { changes: [], unpublishedCommits: [] }, removeStatus: 409 });
    render(<WorktreeStatus projectId="p1" task={task} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Remove worktree' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Remove it' }));
    expect((await screen.findByRole('alert')).textContent).toContain('uncommitted');
    expect(screen.getByRole('dialog')).toBeTruthy();
  });

  it('offers no removal while a run holds the worktree', async () => {
    stub({ row: { ...ROW, state: 'in_use' }, run: 'running' });
    render(<WorktreeStatus projectId="p1" task={task} />);
    expect(await screen.findByText('In use by a run')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Remove worktree' })).toBeNull();
  });
});
