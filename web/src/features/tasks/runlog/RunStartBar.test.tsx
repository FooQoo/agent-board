import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RunStartBar } from './RunStartBar';

afterEach(cleanup);

describe('RunStartBar behind an unfinished card', () => {
  it('keeps Run enabled with the reason and starts out of order only after a confirmation', async () => {
    const onStart = vi.fn(async () => null);
    const onStartOutOfOrder = vi.fn(async () => null);
    render(
      <RunStartBar
        mode="run"
        blockedBy={41}
        onStart={onStart}
        onStartOutOfOrder={onStartOutOfOrder}
      />,
    );
    expect(screen.getByText('Card #41 is not done yet.')).toBeTruthy();
    const run = screen.getByRole('button', { name: 'Run' }) as HTMLButtonElement;
    expect(run.disabled).toBe(false);
    fireEvent.click(run);
    expect(screen.getByText(/Run this card before card #41 is done\?/)).toBeTruthy();
    expect(onStartOutOfOrder).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('button', { name: 'Run it now' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Run' }));
    fireEvent.click(screen.getByRole('button', { name: 'Run it now' }));
    await waitFor(() => expect(onStartOutOfOrder).toHaveBeenCalledTimes(1));
    expect(onStart).not.toHaveBeenCalled();
  });

  it('is the plain Run button when nothing is in the way', () => {
    render(<RunStartBar mode="run" onStart={async () => null} />);
    expect((screen.getByRole('button', { name: 'Run' }) as HTMLButtonElement).disabled).toBe(false);
    expect(screen.queryByText(/is not done yet/)).toBeNull();
  });

  it('keeps the Resume label with a spinner while pending, blocks double submit, and recovers on failure', async () => {
    let settle: (failure: string | null) => void = () => {};
    const onStart = vi.fn(
      () =>
        new Promise<string | null>((resolve) => {
          settle = resolve;
        }),
    );
    const onStarted = vi.fn();
    render(<RunStartBar mode="resume" onStart={onStart} onStarted={onStarted} />);
    const button = screen.getByRole('button', { name: 'Resume' }) as HTMLButtonElement;
    fireEvent.click(button);
    fireEvent.click(button);
    expect(onStart).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(button.disabled).toBe(true);
      expect(button.getAttribute('aria-busy')).toBe('true');
      expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
      expect(button.textContent).toContain('Resume');
    });
    settle('Agent is busy');
    expect((await screen.findByRole('alert')).textContent).toBe('Agent is busy');
    expect(button.disabled).toBe(false);
    expect(button.getAttribute('aria-busy')).toBeNull();
    expect(button.querySelector('.spinner-ui__icon')).toBeNull();
    expect(onStarted).not.toHaveBeenCalled();
  });

  it('shows the spinner on the confirm button when starting out of order and on Stop when queued', async () => {
    let settleOut: (failure: string | null) => void = () => {};
    const onStartOutOfOrder = vi.fn(
      () =>
        new Promise<string | null>((resolve) => {
          settleOut = resolve;
        }),
    );
    const { unmount } = render(
      <RunStartBar mode="run" blockedBy={41} onStartOutOfOrder={onStartOutOfOrder} />,
    );
    fireEvent.click(screen.getByRole('button', { name: 'Run' }));
    const confirm = screen.getByRole('button', { name: 'Run it now' }) as HTMLButtonElement;
    fireEvent.click(confirm);
    fireEvent.click(confirm);
    expect(onStartOutOfOrder).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(confirm.disabled).toBe(true);
      expect(confirm.getAttribute('aria-busy')).toBe('true');
      expect(confirm.querySelector('.spinner-ui__icon')).not.toBeNull();
    });
    settleOut(null);
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Run it now' })).toBeNull());
    unmount();

    let settleStop: (failure: string | null) => void = () => {};
    const onStop = vi.fn(
      () =>
        new Promise<string | null>((resolve) => {
          settleStop = resolve;
        }),
    );
    render(<RunStartBar mode="queued" onStop={onStop} />);
    const stop = screen.getByRole('button', { name: 'Stop the run' }) as HTMLButtonElement;
    fireEvent.click(stop);
    fireEvent.click(stop);
    expect(onStop).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(stop.disabled).toBe(true);
      expect(stop.getAttribute('aria-busy')).toBe('true');
      expect(stop.querySelector('.spinner-ui__icon')).not.toBeNull();
    });
    settleStop(null);
    await waitFor(() => expect(stop.disabled).toBe(false));
  });
});
