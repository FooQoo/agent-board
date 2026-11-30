import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Agent } from '../../shared/api/agents';
import { AgentDefaults } from './AgentDefaults';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const agent = (id: string, name: string, patch: Partial<Agent> = {}): Agent => ({
  id,
  name,
  roles: { planning: false, execution: false },
  tool: 'codex',
  maxSessions: 3,
  isPlanningDefault: false,
  isExecutionDefault: false,
  archivedAt: null,
  connection: null,
  ...patch,
});

const agents = [
  agent('A-1', 'Planner', {
    roles: { planning: true, execution: true },
    maxSessions: 3,
    isPlanningDefault: true,
    isExecutionDefault: true,
  }),
  agent('A-2', 'Builder', { roles: { planning: false, execution: true } }),
  agent('A-3', 'Helper'),
];

const names = (label: string) =>
  Array.from((screen.getByLabelText(label) as HTMLSelectElement).options).map(
    (option) => option.textContent,
  );

it('offers, for each role, only the agents that have it, with the default chosen', () => {
  render(<AgentDefaults projectId="project-a" agents={agents} onSaved={() => {}} />);
  expect(names('Planning default')).toEqual(['Planner']);
  expect(names('Execution default')).toEqual(['Planner', 'Builder']);
  expect((screen.getByLabelText('Execution default') as HTMLSelectElement).value).toBe('A-1');
});

it('saves the agent chosen and hands back the list the server answers', async () => {
  const answered = [agent('A-2', 'Builder', { isExecutionDefault: true })];
  const fetcher = vi.fn().mockResolvedValue(Response.json({ agents: answered }));
  vi.stubGlobal('fetch', fetcher);
  const onSaved = vi.fn();
  render(<AgentDefaults projectId="project-a" agents={agents} onSaved={onSaved} />);
  fireEvent.change(screen.getByLabelText('Execution default'), { target: { value: 'A-2' } });
  await waitFor(() => expect(onSaved).toHaveBeenCalledWith(answered));
  expect(JSON.parse(fetcher.mock.calls[0]?.[1].body)).toEqual({ execution: 'A-2' });
});

it('shows the reason the server gives for refusing a default', async () => {
  vi.stubGlobal(
    'fetch',
    vi.fn().mockResolvedValue(
      Response.json(
        {
          error: {
            code: 'invalid_value',
            reason: 'Only an agent with the execution role can be the execution default.',
          },
        },
        { status: 422 },
      ),
    ),
  );
  render(<AgentDefaults projectId="project-a" agents={agents} onSaved={() => {}} />);
  fireEvent.change(screen.getByLabelText('Execution default'), { target: { value: 'A-2' } });
  expect((await screen.findByRole('alert')).textContent).toBe(
    'Only an agent with the execution role can be the execution default.',
  );
});

it('says so when no agent has a role, and offers nothing to choose', () => {
  render(
    <AgentDefaults projectId="project-a" agents={[agent('A-3', 'Helper')]} onSaved={() => {}} />,
  );
  expect(names('Planning default')).toEqual(['No agent has this role']);
  expect((screen.getByLabelText('Planning default') as HTMLSelectElement).disabled).toBe(true);
});
