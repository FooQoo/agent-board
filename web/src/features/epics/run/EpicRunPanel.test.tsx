import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { EpicRunPanel } from './EpicRunPanel';
import { NO_RUN } from '../../../shared/api/epicRun';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const agents = {
  agents: [
    {
      id: 'A-2',
      name: 'Coder',
      roles: { planning: false, execution: true },
      tool: 'claude-code',
      maxSessions: 3,
      isPlanningDefault: false,
      isExecutionDefault: false,
      archivedAt: null,
      connection: null,
    },
  ],
};
const idle = { ...NO_RUN, agentId: 'A-2' };
const running = { ...idle, state: 'running', currentTaskId: 3, remainingTaskIds: [3, 4] };
const stopped = {
  ...idle,
  state: 'stopped',
  stop: { kind: 'person', taskId: null, message: 'A person stopped the run.' },
};

function stub(handler: (path: string, init?: RequestInit) => Response) {
  const calls: string[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string, init?: RequestInit) => {
      calls.push(`${init?.method ?? 'GET'} ${path}`);
      if (path.endsWith('/agents')) return Response.json(agents);
      return handler(path, init);
    }),
  );
  return calls;
}

describe('EpicRunPanel', () => {
  it('starts the run with one press and no confirmation, then stops it', async () => {
    let started = false;
    const calls = stub((path) => {
      if (path.endsWith('/run/stop')) return Response.json(stopped);
      if (path.endsWith('/run')) {
        const body = started ? running : idle;
        started = true;
        return Response.json(body);
      }
      return Response.json(idle);
    });
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    fireEvent.click(await screen.findByRole('button', { name: 'Run now' }));
    expect(await screen.findByRole('button', { name: 'Stop the run' })).toBeTruthy();
    expect(screen.getByRole('status').textContent).toContain('card #3');
    expect(screen.queryByRole('dialog')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Stop the run' }));
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('Stopped by you'));
    expect(calls).toContain('POST /api/projects/p1/epics/ORDER/run');
    expect(calls).toContain('POST /api/projects/p1/epics/ORDER/run/stop');
    expect(calls.some((call) => call.includes('/series'))).toBe(false);
  });

  it('sets the epic agent from the list of agents', async () => {
    const calls = stub((path, init) => {
      if (path.endsWith('/agent')) return Response.json({ ...idle, agentId: 'A-2' });
      return Response.json(init === undefined ? { ...NO_RUN } : idle);
    });
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    await screen.findByRole('option', { name: 'Coder' });
    fireEvent.change(screen.getByRole('combobox', { name: 'Agent' }), { target: { value: 'A-2' } });
    await waitFor(() => expect(calls).toContain('PUT /api/projects/p1/epics/ORDER/agent'));
  });

  it('shows the server reason when the start is refused', async () => {
    stub((_path, init) =>
      init?.method === 'POST'
        ? Response.json({ error: 'This epic has no agent; choose one for it.' }, { status: 409 })
        : Response.json(idle),
    );
    render(<EpicRunPanel projectId="p1" epicId="GONE" />);
    fireEvent.click(await screen.findByRole('button', { name: 'Run now' }));
    expect((await screen.findByRole('status')).textContent).toContain('no agent');
  });

  it('disables the button and says why while the epic has no agent', async () => {
    stub(() => Response.json({ ...NO_RUN, stop: { kind: 'no_agent', taskId: null, message: '' } }));
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    expect(await screen.findByText(/Choose an agent for this epic/)).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Run now' }) as HTMLButtonElement).disabled).toBe(
      true,
    );
  });

  it('reads a run that is already going when it is shown', async () => {
    stub(() => Response.json(running));
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    expect(await screen.findByRole('button', { name: 'Stop the run' })).toBeTruthy();
  });
});
