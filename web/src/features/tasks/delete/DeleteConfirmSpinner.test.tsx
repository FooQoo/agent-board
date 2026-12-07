import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { DeleteConfirm } from './DeleteConfirm';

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

describe('delete confirm spinner', () => {
  it('shows a spinner on the DeleteConfirm confirm button while waiting', async () => {
    const pendingDelete = deferred<boolean>();
    const onDelete = vi.fn(() => pendingDelete.promise);
    render(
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
  });
});
