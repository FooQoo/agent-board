import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { EpicSeriesPanel } from './EpicSeriesPanel';
import { NO_SERIES } from './seriesApi';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const running = { ...NO_SERIES, state: 'running', activeTaskIds: [3], startedTaskIds: [3] };
const stopped = {
  ...NO_SERIES,
  state: 'stopped',
  stop: { kind: 'person', taskId: null, message: 'A person stopped the series.' },
};

describe('EpicSeriesPanel', () => {
  it('says the series waits for a free session slot', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () =>
        Response.json({ ...NO_SERIES, state: 'running', nextTaskId: 4, waitingForSlot: true }),
      ),
    );
    render(<EpicSeriesPanel projectId="p1" epicId="ORDER" />);
    expect(await screen.findByText(/Waiting for a free session slot/)).toBeTruthy();
  });

  it('starts the series with one press and no confirmation, then stops it', async () => {
    const calls: string[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn(async (path: string, init?: RequestInit) => {
        calls.push(`${init?.method ?? 'GET'} ${path}`);
        if (path.endsWith('/series/start')) return Response.json(running);
        if (path.endsWith('/series/stop')) return Response.json(stopped);
        return Response.json(NO_SERIES);
      }),
    );
    render(<EpicSeriesPanel projectId="p1" epicId="ORDER" />);
    fireEvent.click(await screen.findByRole('button', { name: 'Run in order' }));
    expect(await screen.findByRole('button', { name: 'Stop the series' })).toBeTruthy();
    expect(screen.getByRole('status').textContent).toContain('card #3');
    expect(screen.queryByRole('dialog')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Stop the series' }));
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('Stopped by you'));
    expect(calls).toContain('POST /api/projects/p1/epics/ORDER/series/start');
    expect(calls).toContain('POST /api/projects/p1/epics/ORDER/series/stop');
  });

  it('shows the server reason when the start is refused', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async (_path: string, init?: RequestInit) =>
        init?.method === 'POST'
          ? Response.json({ error: { reason: 'No epic has this EPIC-ID.' } }, { status: 404 })
          : Response.json(NO_SERIES),
      ),
    );
    render(<EpicSeriesPanel projectId="p1" epicId="GONE" />);
    fireEvent.click(await screen.findByRole('button', { name: 'Run in order' }));
    expect((await screen.findByRole('status')).textContent).toContain('No epic has this EPIC-ID.');
  });

  it('reads a series that is already running when it is shown', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => Response.json(running)),
    );
    render(<EpicSeriesPanel projectId="p1" epicId="ORDER" />);
    expect(await screen.findByRole('button', { name: 'Stop the series' })).toBeTruthy();
  });
});
