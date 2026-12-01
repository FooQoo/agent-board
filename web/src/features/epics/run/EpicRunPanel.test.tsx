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
  it('has no button that starts or stops the run: a card starts it', async () => {
    const calls = stub(() => Response.json(idle));
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    await screen.findByRole('option', { name: 'Coder' });
    expect(screen.queryByRole('button')).toBeNull();
    expect(calls.every((call) => call.startsWith('GET '))).toBe(true);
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

  it('shows the server reason when the agent change is refused', async () => {
    stub((_path, init) =>
      init?.method === 'PUT'
        ? Response.json({ error: 'Agent A-2 is not a live agent.' }, { status: 409 })
        : Response.json({ ...NO_RUN }),
    );
    render(<EpicRunPanel projectId="p1" epicId="ORDER" />);
    await screen.findByRole('option', { name: 'Coder' });
    fireEvent.change(screen.getByRole('combobox', { name: 'Agent' }), { target: { value: 'A-2' } });
    expect((await screen.findByRole('status')).textContent).toContain('not a live agent');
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
