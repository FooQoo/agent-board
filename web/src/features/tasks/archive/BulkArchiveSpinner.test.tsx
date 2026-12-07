import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { TaskSummary } from '@/shared/api/contracts';
import '@/shared/i18n';
import { BulkArchiveDialog } from './BulkArchiveDialog';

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

describe('bulk archive spinner', () => {
  it('shows a spinner on the BulkArchiveDialog confirm button while waiting', async () => {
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
