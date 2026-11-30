import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RunStartBar } from './RunStartBar';

afterEach(cleanup);

describe('RunStartBar behind an unfinished card', () => {
  it('disables Run with the reason and starts out of order only after a confirmation', async () => {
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
    expect((screen.getByRole('button', { name: 'Run' }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: 'Run out of order' }));
    expect(onStartOutOfOrder).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.getByRole('button', { name: 'Run out of order' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Run out of order' }));
    fireEvent.click(screen.getByRole('button', { name: 'Run it now' }));
    await waitFor(() => expect(onStartOutOfOrder).toHaveBeenCalledTimes(1));
    expect(onStart).not.toHaveBeenCalled();
  });

  it('is the plain Run button when nothing is in the way', () => {
    render(<RunStartBar mode="run" onStart={async () => null} />);
    expect((screen.getByRole('button', { name: 'Run' }) as HTMLButtonElement).disabled).toBe(false);
    expect(screen.queryByRole('button', { name: 'Run out of order' })).toBeNull();
  });
});
