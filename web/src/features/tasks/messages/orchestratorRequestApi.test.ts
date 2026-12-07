import { afterEach, expect, it, vi } from 'vitest';
import { answerOrchestratorRequest } from './orchestratorRequestApi';

afterEach(() => vi.unstubAllGlobals());

it('approves or denies with a POST', async () => {
  const fetcher = vi.fn().mockImplementation(async () => Response.json({ ok: true }));
  vi.stubGlobal('fetch', fetcher);
  await answerOrchestratorRequest('p1', 'Q-1', 'approve');
  await answerOrchestratorRequest('p1', 'Q-2', 'deny');
  const calls = fetcher.mock.calls.map((c) => [c[0], c[1].method]);
  expect(calls).toEqual([
    ['/api/projects/p1/orchestrators/requests/Q-1/approve', 'POST'],
    ['/api/projects/p1/orchestrators/requests/Q-2/deny', 'POST'],
  ]);
});
