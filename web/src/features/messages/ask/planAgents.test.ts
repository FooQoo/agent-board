import { describe, expect, it } from 'vitest';
import type { Agent } from '../../../shared/model/agents';
import {
  canSendPlan,
  chosenAgentId,
  planAgentOptions,
  planAgentState,
  planningDefault,
} from './planAgents';

function agent(id: string, over: Partial<Agent> = {}): Agent {
  return {
    id,
    name: id,
    roles: { planning: true, execution: true },
    maxSessions: 1,
    tool: 'claude-code',
    archivedAt: null,
    connection: null,
    ...over,
  };
}

describe('the agent that plans a request', () => {
  it('defaults to the first live agent with the planning role, by ID number', () => {
    const agents = [
      agent('A-10'),
      agent('A-2'),
      agent('A-1', { archivedAt: '2026-11-30T00:00:00Z' }),
      agent('A-3', { roles: { planning: false, execution: true } }),
    ];
    expect(planningDefault(agents)?.id).toBe('A-2');
    expect(planningDefault([agent('A-1', { roles: { planning: false, execution: true } })])).toBe(
      null,
    );
  });

  it('offers only the live agents with a tool', () => {
    const agents = [agent('A-3'), agent('A-1', { tool: null }), agent('A-2')];
    expect(planAgentOptions(agents).map((a) => a.id)).toEqual(['A-2', 'A-3']);
  });

  it('starts on the default and says why when the default cannot plan', () => {
    expect(planAgentState([agent('A-1'), agent('A-2')])).toMatchObject({
      defaultId: 'A-1',
      missing: null,
    });
    expect(planAgentState([agent('A-1', { tool: null }), agent('A-2')])).toMatchObject({
      defaultId: null,
      missing: 'tool',
    });
    expect(
      planAgentState([agent('A-1', { roles: { planning: false, execution: true } })]),
    ).toMatchObject({ defaultId: null, missing: 'role' });
  });

  it('holds the send only when no agent has the planning role and none is chosen', () => {
    const noRole = planAgentState([agent('A-1', { roles: { planning: false, execution: true } })]);
    expect(canSendPlan(noRole, null)).toBe(false);
    expect(canSendPlan(noRole, 'A-1')).toBe(true);
    // A default without a tool is left to the server, which answers with the reason.
    expect(canSendPlan(planAgentState([agent('A-1', { tool: null })]), null)).toBe(true);
    expect(canSendPlan({ kind: 'loading' }, null)).toBe(true);
  });

  it('sends an agent only when it is not the default', () => {
    const state = planAgentState([agent('A-1'), agent('A-2')]);
    expect(chosenAgentId(state, 'A-1')).toBeUndefined();
    expect(chosenAgentId(state, 'A-2')).toBe('A-2');
    expect(chosenAgentId(state, null)).toBeUndefined();
    expect(chosenAgentId({ kind: 'off' }, 'A-2')).toBeUndefined();
  });
});
