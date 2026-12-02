import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { AskAiDialog } from './AskAiDialog';
import type { PickerTask } from './pickerTasks';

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

const RUNNING_CARD: PickerTask = {
  id: 552,
  title: 'Jump from a result',
  taskStatus: 'doing',
  agentStatus: 'running',
};

describe('AskAiDialog send spinner', () => {
  it('swaps the send icon for the shared spinner while waiting, blocks double submit, and closes on success', async () => {
    const user = userEvent.setup();
    const pending = deferred();
    const onSubmit = vi.fn(() => pending.promise);
    const onClose = vi.fn();

    render(<AskAiDialog onClose={onClose} onSubmit={onSubmit} />);
    await user.type(
      screen.getByRole('textbox', { name: 'What would you like done?' }),
      'Add a dark theme toggle',
    );
    const button = screen.getByRole('button', { name: 'Send request' }) as HTMLButtonElement;
    expect(button.querySelector('.spinner-ui__icon')).toBeNull();
    expect(button.getAttribute('aria-busy')).toBeNull();

    fireEvent.click(button);
    fireEvent.click(button);
    expect(onSubmit).toHaveBeenCalledTimes(1);

    await waitFor(() => {
      expect(button.disabled).toBe(true);
      expect(button.getAttribute('aria-busy')).toBe('true');
      expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
      expect(button.textContent).toContain('Send request');
    });

    pending.resolve();
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  });

  it('clears the spinner on failure, keeps the typed text, and allows resending', async () => {
    const user = userEvent.setup();
    const first = deferred();
    const onSubmit = vi
      .fn()
      .mockImplementationOnce(() => first.promise)
      .mockResolvedValueOnce(undefined);
    const onClose = vi.fn();

    render(<AskAiDialog kind="sheet" onClose={onClose} onSubmit={onSubmit} />);
    const input = screen.getByRole('textbox', {
      name: 'What would you like done?',
    }) as HTMLTextAreaElement;
    await user.type(input, 'Keep this draft');
    const button = screen.getByRole('button', { name: 'Send request' }) as HTMLButtonElement;

    fireEvent.click(button);
    await waitFor(() => expect(button.querySelector('.spinner-ui__icon')).not.toBeNull());

    first.reject(new Error('Server refused'));
    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain('Server refused');
      expect(button.disabled).toBe(false);
      expect(button.getAttribute('aria-busy')).toBeNull();
      expect(button.querySelector('.spinner-ui__icon')).toBeNull();
    });
    expect(input.value).toBe('Keep this draft');

    await user.click(button);
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  });

  it('keeps the card-targeted send label while spinning', async () => {
    const user = userEvent.setup();
    const pending = deferred();
    const onSubmit = vi.fn(() => pending.promise);

    render(<AskAiDialog tasks={[RUNNING_CARD]} onClose={vi.fn()} onSubmit={onSubmit} />);
    await user.click(screen.getByRole('button', { name: 'Card' }));
    await user.click(await screen.findByRole('button', { name: /#552/ }));
    await user.click(screen.getByRole('radio', { name: 'Stop the run' }));
    await user.type(
      screen.getByRole('textbox', { name: 'What would you like done?' }),
      'Change direction',
    );
    const button = screen.getByRole('button', { name: 'Stop and send' }) as HTMLButtonElement;
    fireEvent.click(button);
    await waitFor(() => {
      expect(button.getAttribute('aria-busy')).toBe('true');
      expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
      expect(button.textContent).toContain('Stop and send');
    });
    pending.resolve();
  });
});
