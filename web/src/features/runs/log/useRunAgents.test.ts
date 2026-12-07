import { describe, expect, it } from 'vitest';
import type { Agent } from '../../../shared/model/agents';
import { runAgentOptions } from './useRunAgents';

function agent(id: string, over: Partial<Agent> = {}): Agent {
  return {
    id,
    name: `Agent ${id}`,
    roles: { planning: false, execution: true },
    maxSessions: 3,
    tool: 'claude-code',
    archivedAt: null,
    connection: null,
    ...over,
  };
}

describe('runAgentOptions', () => {
  it('offers live agents with the execution role and a tool, in ID order', () => {
    const offered = runAgentOptions([
      agent('A-10'),
      agent('A-2'),
      agent('A-3', { roles: { planning: true, execution: false } }),
      agent('A-4', { tool: null }),
      agent('A-5', { archivedAt: '2026-01-01T00:00:00Z' }),
    ]);
    expect(offered.map((a) => a.id)).toEqual(['A-2', 'A-10']);
  });
});
