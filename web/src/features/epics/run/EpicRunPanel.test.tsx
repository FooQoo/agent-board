import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { EpicRunPanel } from './EpicRunPanel';
import { NO_RUN } from '../../../shared/api/epicRun';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const running = { ...NO_RUN, state: 'running', currentTaskId: 3, remainingTaskIds: [3, 4] };

function stub(handler: (path: string, init?: RequestInit) => Response) {
  const calls: string[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string, init?: RequestInit) => {
      calls.push(`${init?.method ?? 'GET'} ${path}`);
      return handler(path, init);
    }),
  );
  return calls;
}

describe('EpicRunPanel', () => {
  it('has no button that starts or stops the run and no agent of its own', async () => {
    const calls = stub(() =>
      Response.json({ ...NO_RUN, mode: 'sequential', modeReason: 'no subagents' }),
    );
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    await screen.findByRole('status');
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.queryByRole('combobox')).toBeNull();
    expect(calls).toEqual(['GET /api/projects/p1/epics/ORDER/run']);
  });

  it('says why while no agent can run the epic', async () => {
    stub(() => Response.json({ ...NO_RUN, stop: { kind: 'no_agent', taskId: null, message: '' } }));
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    expect(await screen.findByText(/No agent can run this epic/)).toBeTruthy();
  });

  it('reads a run that is already going when it is shown', async () => {
    stub(() => Response.json(running));
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    expect((await screen.findByRole('status')).textContent).toContain('card #3');
  });
});
