import { afterEach, expect, it, vi } from 'vitest';
import { saveAgent, saveDefaults } from './api';

afterEach(() => vi.unstubAllGlobals());

const agent = {
  id: 'A-2',
  name: 'Screens',
  roles: { planning: false, execution: true },
  tool: 'codex',
  maxSessions: 3,
  isPlanningDefault: false,
  isExecutionDefault: false,
  archivedAt: null,
  connection: null,
};

it('registers an agent with its tool, and leaves the tool out when none is chosen', async () => {
  const fetcher = vi.fn().mockImplementation(async () => Response.json({ agent }, { status: 201 }));
  vi.stubGlobal('fetch', fetcher);

  await expect(
    saveAgent('project-a', { name: 'Screens', roles: agent.roles, tool: 'codex' }),
  ).resolves.toEqual(agent);
  expect(JSON.parse(fetcher.mock.calls[0]?.[1].body)).toEqual({
    name: 'Screens',
    roles: { planning: false, execution: true },
    tool: 'codex',
  });
  await saveAgent('project-a', { name: 'Screens', roles: agent.roles, tool: null });
  expect(JSON.parse(fetcher.mock.calls[1]?.[1].body)).toEqual({
    name: 'Screens',
    roles: { planning: false, execution: true },
  });
});

it('changes an agent with a PATCH that carries its tool', async () => {
  const fetcher = vi
    .fn()
    .mockResolvedValue(Response.json({ agent: { ...agent, tool: 'claude-code' } }));
  vi.stubGlobal('fetch', fetcher);

  await expect(
    saveAgent('project-a', { name: 'Screens', roles: agent.roles, tool: 'claude-code' }, 'A-2'),
  ).resolves.toMatchObject({ tool: 'claude-code' });
  expect(fetcher).toHaveBeenCalledWith(
    '/api/projects/project-a/agents/A-2',
    expect.objectContaining({ method: 'PATCH' }),
  );
});

it('fails a save that the server refuses', async () => {
  vi.stubGlobal(
    'fetch',
    vi
      .fn()
      .mockResolvedValue(
        Response.json({ error: { code: 'invalid_value', reason: 'bad tool' } }, { status: 422 }),
      ),
  );
  await expect(
    saveAgent('project-a', { name: 'S', roles: agent.roles, tool: 'codex' }, 'A-2'),
  ).rejects.toThrow('bad tool');
});

it('sets a default with a PUT and keeps the live agents of the answer', async () => {
  const archived = { ...agent, id: 'A-3', archivedAt: '2026-11-30T00:00:00Z' };
  const fetcher = vi.fn().mockResolvedValue(Response.json({ agents: [agent, archived] }));
  vi.stubGlobal('fetch', fetcher);

  await expect(saveDefaults('project-a', { execution: 'A-2' })).resolves.toEqual([agent]);
  expect(fetcher).toHaveBeenCalledWith(
    '/api/projects/project-a/agents/defaults',
    expect.objectContaining({ method: 'PUT' }),
  );
  expect(JSON.parse(fetcher.mock.calls[0]?.[1].body)).toEqual({ execution: 'A-2' });
});
