import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { ThemeDialog } from './ThemeDialog';

afterEach(cleanup);

/** A response the test answers when it chooses. */
function gate<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function expectWaiting(button: HTMLElement) {
  expect((button as HTMLButtonElement).disabled).toBe(true);
  expect(button.getAttribute('aria-busy')).toBe('true');
  expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
}

describe('ThemeDialog submit', () => {
  it('submits from the footer, waits with the spinner, and refuses a second save', async () => {
    const pending = gate<boolean>();
    const onSave = vi.fn(() => pending.promise);
    const onClose = vi.fn();
    render(
      <ThemeDialog
        kind="dialog"
        theme={{ mode: 'light', accent: 'blue' }}
        themeName={(value) => `${value.mode} ${value.accent}`}
        saveError={false}
        onSave={onSave}
        onClose={onClose}
      />,
    );
    const save = await screen.findByRole('button', { name: 'Save' });
    expect(save.getAttribute('type')).toBe('submit');
    fireEvent.click(save);
    expectWaiting(screen.getByRole('button', { name: 'Save' }));
    fireEvent.submit(document.getElementById(save.getAttribute('form') ?? '') as HTMLFormElement);
    expect(onSave).toHaveBeenCalledTimes(1);
    await act(async () => pending.resolve(true));
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  });
});
