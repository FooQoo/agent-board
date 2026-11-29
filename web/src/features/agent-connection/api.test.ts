import { afterEach, expect, it, vi } from 'vitest';
import { issueConnectCode, saveAgent } from './api';

afterEach(() => vi.unstubAllGlobals());

it('issues a code with the JSON body required by the local endpoint', async () => {
  const connectCode = { code: 'ABCD2345', expiresAt: '2026-10-10T01:10:00Z' };
  const fetcher = vi.fn().mockResolvedValue(Response.json({ connectCode }));
  vi.stubGlobal('fetch', fetcher);

  await expect(issueConnectCode('project-a', 'A-1')).resolves.toEqual(connectCode);
  expect(fetcher).toHaveBeenCalledWith(
    '/api/projects/project-a/agents/A-1/connect-code',
    expect.objectContaining({
      method: 'POST',
      headers: expect.objectContaining({ 'Content-Type': 'application/json' }),
      body: '{}',
    }),
  );
});

const agent = {
  id: 'A-2',
  name: 'Screens',
  role: 'UI',
  tool: 'codex',
  isDefault: false,
  archivedAt: null,
  connection: null,
};

it('registers an agent with its tool, and leaves the tool out when none is chosen', async () => {
  const fetcher = vi.fn().mockImplementation(async () => Response.json({ agent }, { status: 201 }));
  vi.stubGlobal('fetch', fetcher);

  await expect(
    saveAgent('project-a', { name: 'Screens', role: 'UI', tool: 'codex' }),
  ).resolves.toEqual(agent);
  expect(JSON.parse(fetcher.mock.calls[0]?.[1].body)).toEqual({
    name: 'Screens',
    role: 'UI',
    tool: 'codex',
  });
  await saveAgent('project-a', { name: 'Screens', role: '', tool: null });
  expect(JSON.parse(fetcher.mock.calls[1]?.[1].body)).toEqual({ name: 'Screens', role: '' });
});

it('changes an agent with a PATCH that carries its tool', async () => {
  const fetcher = vi
    .fn()
    .mockResolvedValue(Response.json({ agent: { ...agent, tool: 'claude-code' } }));
  vi.stubGlobal('fetch', fetcher);

  await expect(
    saveAgent('project-a', { name: 'Screens', role: 'UI', tool: 'claude-code' }, 'A-2'),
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
    saveAgent('project-a', { name: 'S', role: '', tool: 'codex' }, 'A-2'),
  ).rejects.toThrow();
});
