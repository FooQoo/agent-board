import { afterEach, expect, it, vi } from 'vitest';
import { answerOrchestratorRequest, loadOrchestrators, revokeOrchestrator } from './orchestrators';

afterEach(() => vi.unstubAllGlobals());

it('reads the approved chats of a project', async () => {
  const fetcher = vi.fn().mockResolvedValueOnce(Response.json({ orchestrators: [{ id: 'C-1' }] }));
  vi.stubGlobal('fetch', fetcher);
  await expect(loadOrchestrators('p1')).resolves.toEqual([{ id: 'C-1' }]);
  expect(fetcher.mock.calls[0]?.[0]).toBe('/api/projects/p1/orchestrators');
});

it('approves or denies with a POST and revokes with a DELETE', async () => {
  const fetcher = vi.fn().mockImplementation(async () => Response.json({ ok: true }));
  vi.stubGlobal('fetch', fetcher);
  await answerOrchestratorRequest('p1', 'Q-1', 'approve');
  await answerOrchestratorRequest('p1', 'Q-2', 'deny');
  await revokeOrchestrator('p1', 'C-9');
  const calls = fetcher.mock.calls.map((c) => [c[0], c[1].method]);
  expect(calls).toEqual([
    ['/api/projects/p1/orchestrators/requests/Q-1/approve', 'POST'],
    ['/api/projects/p1/orchestrators/requests/Q-2/deny', 'POST'],
    ['/api/projects/p1/orchestrators/C-9', 'DELETE'],
  ]);
});

it('sends the note of an Other choice as the body of a denial', async () => {
  const fetcher = vi.fn().mockImplementation(async () => Response.json({ ok: true }));
  vi.stubGlobal('fetch', fetcher);
  await answerOrchestratorRequest('p1', 'Q-3', 'deny', 'not this one');
  await answerOrchestratorRequest('p1', 'Q-4', 'approve', 'ignored');
  const bodies = fetcher.mock.calls.map((c) => [c[0], JSON.parse(c[1].body)]);
  expect(bodies).toEqual([
    ['/api/projects/p1/orchestrators/requests/Q-3/deny', { text: 'not this one' }],
    ['/api/projects/p1/orchestrators/requests/Q-4/approve', {}],
  ]);
});

it('reports a refused revoke', async () => {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json({}, { status: 404 })));
  await expect(revokeOrchestrator('p1', 'C-9')).rejects.toThrow();
});
