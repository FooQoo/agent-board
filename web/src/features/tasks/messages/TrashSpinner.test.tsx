import { QueryClient } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '@/shared/api/contracts';
import type { Message } from '@/shared/data/api/contracts';
import type { DataCore } from '@/shared/data/core';
import { DataProvider } from '@/shared/data/react';
import '@/shared/i18n';
import { BulkArchiveDialog } from '../archive/BulkArchiveDialog';
import { DeleteConfirm } from '../delete/DeleteConfirm';
import { Rows } from './MessageRowList';
import type { PeriodicSummary, SummariesApi } from './model/messages';
import type { SettledApi, SettledPage } from './model/settled';
import { SummaryList } from './SummaryList';
import { useSettledMessages } from './useSettledMessages';
import { useSummaries } from './useSummaries';

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

afterEach(cleanup);

function deferred<T = void>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

const question = (id: string, title: string): Message => ({
  id,
  type: 'question',
  from: 'ai',
  to: 'human',
  turn: null,
  title,
  createdAt: '2026-11-20T09:00:00Z',
  tasks: [],
  epicId: null,
});

const request = (id: string, title: string): Message => ({
  id,
  type: 'request',
  from: 'human',
  to: 'ai',
  turn: 'ai',
  title,
  createdAt: '2026-11-20T09:00:00Z',
  tasks: [],
  epicId: null,
});

const summary = (id: string): PeriodicSummary => ({
  id,
  from: '2026-11-20T09:00:00Z',
  to: '2026-11-20T10:00:00Z',
  results: [{ taskId: 1, version: 1, title: `Result ${id}` }],
});

function withData(node: React.ReactNode) {
  const core = {
    queryClient: new QueryClient(),
    subscribeChanges: () => () => {},
  } as unknown as DataCore;
  return render(
    <DataProvider adapter={{} as never} core={core}>
      {node}
    </DataProvider>,
  );
}

describe('trash, archive, and withdraw spinners', () => {
  it('shows a spinner only on the pending question row trash button, prevents repeat sends, and restores on error', async () => {
    const first = deferred();
    const setAside = vi
      .fn()
      .mockImplementationOnce(() => first.promise)
      .mockResolvedValueOnce(undefined);
    const page: SettledPage = {
      messages: [question('Q-1', 'First'), question('Q-2', 'Second')],
      nextCursor: null,
      setAside: [],
    };
    const api: SettledApi = { list: async () => page, setAside };

    function Harness() {
      const settled = useSettledMessages(api, PROJECT, 'question');
      return <Rows rows={settled.messages} onOpen={() => {}} variant="dialog" settled={settled} />;
    }

    withData(<Harness />);
    const trash1 = (await screen.findByRole('button', {
      name: 'Remove Q-1 from the list',
    })) as HTMLButtonElement;
    const trash2 = screen.getByRole('button', {
      name: 'Remove Q-2 from the list',
    }) as HTMLButtonElement;

    fireEvent.click(trash1);
    fireEvent.click(trash1);

    await waitFor(() => {
      expect(setAside).toHaveBeenCalledTimes(1);
      expect(trash1.disabled).toBe(true);
      expect(trash1.getAttribute('aria-busy')).toBe('true');
      expect(trash1.querySelector('.spinner-ui__icon')).not.toBeNull();
    });
    expect(trash2.disabled).toBe(false);
    expect(trash2.querySelector('.spinner-ui__icon')).toBeNull();

    first.reject(new Error('offline'));
    await waitFor(() => {
      expect(screen.getByRole('alert')).toBeTruthy();
      expect(trash1.disabled).toBe(false);
      expect(trash1.querySelector('.spinner-ui__icon')).toBeNull();
    });

    fireEvent.click(trash1);
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Remove Q-1 from the list' })).toBeNull(),
    );
    expect(setAside).toHaveBeenCalledTimes(2);
  });

  it('shows a spinner on the request removal confirm button only for the confirmed row', async () => {
    const pending = deferred();
    const setAside = vi.fn(() => pending.promise);
    const page: SettledPage = {
      messages: [request('R-1', 'One'), request('R-2', 'Two')],
      nextCursor: null,
      setAside: [],
    };
    const api: SettledApi = { list: async () => page, setAside };

    function Harness() {
      const settled = useSettledMessages(api, PROJECT, 'request');
      return <Rows rows={settled.messages} onOpen={() => {}} variant="dialog" settled={settled} />;
    }

    withData(<Harness />);
    const row1Trash = (await screen.findByRole('button', {
      name: 'Remove R-1 from the list',
    })) as HTMLButtonElement;
    fireEvent.click(row1Trash);

    const confirm = screen.getByRole('button', { name: 'Remove' }) as HTMLButtonElement;
    expect(confirm.querySelector('.spinner-ui__icon')).toBeNull();

    fireEvent.click(confirm);
    fireEvent.click(confirm);

    await waitFor(() => {
      expect(setAside).toHaveBeenCalledTimes(1);
      expect(confirm.disabled).toBe(true);
      expect(confirm.getAttribute('aria-busy')).toBe('true');
      expect(confirm.querySelector('.spinner-ui__icon')).not.toBeNull();
    });
    const row2Trash = screen.getByRole('button', {
      name: 'Remove R-2 from the list',
    }) as HTMLButtonElement;
    expect(row2Trash.querySelector('.spinner-ui__icon')).toBeNull();

    pending.resolve();
    await waitFor(() => expect(screen.queryByText('One')).toBeNull());
  });

  it('shows a spinner on the pending summary trash button without affecting other summaries', async () => {
    const pending = deferred();
    const dismiss = vi.fn(() => pending.promise);
    const api: SummariesApi = { list: async () => [summary('s1'), summary('s2')], dismiss };

    function Harness() {
      const controller = useSummaries(api, PROJECT);
      return <SummaryList controller={controller} variant="dialog" />;
    }

    withData(<Harness />);
    const buttons = (await screen.findAllByRole('button', {
      name: 'Delete this summary',
    })) as HTMLButtonElement[];
    const [firstBtn, secondBtn] = buttons;
    expect(firstBtn).toBeDefined();
    expect(secondBtn).toBeDefined();
    if (!firstBtn || !secondBtn) return;

    fireEvent.click(firstBtn);
    fireEvent.click(firstBtn);

    await waitFor(() => {
      expect(dismiss).toHaveBeenCalledTimes(1);
      expect(firstBtn.disabled).toBe(true);
      expect(firstBtn.getAttribute('aria-busy')).toBe('true');
      expect(firstBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
    });
    expect(secondBtn.disabled).toBe(false);
    expect(secondBtn.querySelector('.spinner-ui__icon')).toBeNull();

    pending.resolve();
    await waitFor(() => expect(screen.queryByText('Result s1')).toBeNull());
  });

  it('shows a spinner on DeleteConfirm and BulkArchiveDialog confirm buttons while waiting', async () => {
    const pendingDelete = deferred<boolean>();
    const onDelete = vi.fn(() => pendingDelete.promise);
    const { unmount } = render(
      <DeleteConfirm
        task={{ id: 4, title: 'Old task' }}
        action="delete"
        saving={false}
        focusOnMount={false}
        onCancel={vi.fn()}
        onConfirm={onDelete}
      />,
    );
    const deleteBtn = screen.getByRole('button', { name: 'Delete' }) as HTMLButtonElement;
    fireEvent.click(deleteBtn);
    fireEvent.click(deleteBtn);
    expect(onDelete).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(deleteBtn.disabled).toBe(true);
      expect(deleteBtn.getAttribute('aria-busy')).toBe('true');
      expect(deleteBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
      expect(deleteBtn.textContent).toContain('Delete');
    });
    pendingDelete.resolve(false);
    await waitFor(() => {
      expect(screen.getByRole('alert')).toBeTruthy();
      expect(deleteBtn.disabled).toBe(false);
      expect(deleteBtn.querySelector('.spinner-ui__icon')).toBeNull();
    });
    unmount();

    const pendingBulk = deferred<void>();
    const onBulk = vi.fn(() => pendingBulk.promise);
    render(
      <BulkArchiveDialog
        projectName="demo"
        targets={[{ id: 7, title: 'Finished', assignee: 'ai' } as TaskSummary]}
        saving={false}
        submitLabel="Archive card"
        onConfirm={onBulk}
        onCancel={vi.fn()}
      />,
    );
    const archiveBtn = screen.getByRole('button', { name: 'Archive card' }) as HTMLButtonElement;
    fireEvent.click(archiveBtn);
    fireEvent.click(archiveBtn);
    expect(onBulk).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(archiveBtn.disabled).toBe(true);
      expect(archiveBtn.getAttribute('aria-busy')).toBe('true');
      expect(archiveBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
      expect(archiveBtn.textContent).toContain('Archive card');
    });
    pendingBulk.reject(new Error('Archive failed'));
    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain('Archive failed');
      expect(archiveBtn.disabled).toBe(false);
      expect(archiveBtn.querySelector('.spinner-ui__icon')).toBeNull();
    });
  });
});
