import { afterEach, expect, it, vi } from 'vitest';
import { loadOrchestrators, revokeOrchestrator } from './orchestratorApi';

afterEach(() => vi.unstubAllGlobals());

it('reads the approved chats of a project', async () => {
  const fetcher = vi.fn().mockResolvedValueOnce(Response.json({ orchestrators: [{ id: 'C-1' }] }));
  vi.stubGlobal('fetch', fetcher);
  await expect(loadOrchestrators('p1')).resolves.toEqual([{ id: 'C-1' }]);
  expect(fetcher.mock.calls[0]?.[0]).toBe('/api/projects/p1/orchestrators');
});

it('revokes with a DELETE', async () => {
  const fetcher = vi.fn().mockImplementation(async () => Response.json({ ok: true }));
  vi.stubGlobal('fetch', fetcher);
  await revokeOrchestrator('p1', 'C-9');
  const calls = fetcher.mock.calls.map((c) => [c[0], c[1].method]);
  expect(calls).toEqual([['/api/projects/p1/orchestrators/C-9', 'DELETE']]);
});

it('reports a refused revoke', async () => {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json({}, { status: 404 })));
  await expect(revokeOrchestrator('p1', 'C-9')).rejects.toThrow();
});
