import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { ChatComposer } from './ChatComposer';

afterEach(cleanup);

function deferred<T = null>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

describe('run log action spinners', () => {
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
