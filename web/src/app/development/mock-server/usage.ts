import type { EpicUsage, RunUsage, TaskUsage, Usage } from '../../../shared/usage/types.ts';
import type { Routes } from './types.ts';
import { json, projectNotFound } from './wire.ts';

// The token usage of the sample cards and epic. A real run reports what its provider gave, so the
// samples cover each state the screens draw: tokens with a cost, tokens only, a run that reported
// nothing, and a card that never ran.

const USAGE_ROUTE = /^\/api\/projects\/([^/]+)\/(?:tasks\/(\d+)|epics\/([^/]+))\/usage$/;

const recorded = (
  input: number,
  output: number,
  cacheRead: number,
  cacheWrite: number,
  costs: Usage['costs'] = [],
): Usage => ({
  tokens: {
    input,
    output,
    cacheRead,
    cacheWrite,
    thought: 0,
    total: input + output + cacheRead + cacheWrite,
  },
  costs,
  recordedAttempts: 1,
  unrecordedAttempts: 0,
});

const sum = (parts: readonly (Usage | null)[]): Usage | null => {
  const used = parts.filter((part): part is Usage => part !== null);
  if (used.length === 0) return null;
  const costs = new Map<string, number>();
  const tokens = { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, thought: 0, total: 0 };
  for (const part of used) {
    for (const key of Object.keys(tokens) as (keyof typeof tokens)[])
      tokens[key] += part.tokens[key];
    for (const cost of part.costs)
      costs.set(cost.currency, (costs.get(cost.currency) ?? 0) + cost.amount);
  }
  return {
    tokens,
    costs: [...costs].map(([currency, amount]) => ({ currency, amount })),
    recordedAttempts: used.reduce((n, part) => n + part.recordedAttempts, 0),
    unrecordedAttempts:
      used.reduce((n, part) => n + part.unrecordedAttempts, 0) + (parts.length - used.length),
  };
};

const run = (n: number, startedAt: string, usage: Usage | null): RunUsage => ({
  run: n,
  workId: 40 + n,
  startedAt,
  endedAt: startedAt.replace(/:00Z$/, ':45Z'),
  usage,
});

const CARD_RUNS: Record<number, RunUsage[]> = {
  // Two runs that both reported tokens and a cost.
  8: [
    run(
      1,
      '2026-11-20T01:00:00Z',
      recorded(8200, 2100, 41000, 3300, [{ amount: 0.42, currency: 'USD' }]),
    ),
    run(
      2,
      '2026-11-20T03:30:00Z',
      recorded(5100, 1700, 25000, 900, [{ amount: 0.27, currency: 'USD' }]),
    ),
  ],
  // Tokens only: this provider reports no cost.
  9: [run(1, '2026-11-21T02:00:00Z', recorded(12400, 3800, 0, 0))],
  11: [
    run(
      1,
      '2026-11-22T01:00:00Z',
      recorded(30200, 9100, 120000, 7000, [{ amount: 1.18, currency: 'USD' }]),
    ),
  ],
  // One run reported, one did not.
  12: [
    run(
      1,
      '2026-11-22T05:00:00Z',
      recorded(9000, 2500, 30000, 1200, [{ amount: 0.5, currency: 'USD' }]),
    ),
    run(2, '2026-11-22T07:00:00Z', null),
  ],
  // The only run reported nothing.
  13: [run(1, '2026-11-23T01:00:00Z', null)],
};

function taskUsage(id: number): TaskUsage {
  const runs = CARD_RUNS[id] ?? [];
  return { usage: sum(runs.map((each) => each.usage)), runs };
}

function epicUsage(): EpicUsage {
  const cards = sum([11, 12].map((id) => taskUsage(id).usage));
  const own = recorded(4200, 1500, 18000, 600, [{ amount: 0.19, currency: 'USD' }]);
  return { total: sum([cards, own]), cards, run: own, cardCount: 3 };
}

/** The usage of a card and of an epic. */
export const usageRoutes: Routes = (context, request) => {
  const match = request.method === 'GET' ? USAGE_ROUTE.exec(request.url.pathname) : null;
  if (!match) return null;
  if (!context.boards()[match[1] ?? '']) return projectNotFound();
  return json(200, match[2] ? taskUsage(Number(match[2])) : epicUsage());
};
