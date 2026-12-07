import { useEffect, useState } from 'react';
import type { Agent } from '../../../shared/model/agents';
import { type PlanAgentState, canSendPlan, chosenAgentId, planAgentState } from './planAgents';

/**
 * The agents of the planning menu, read once when the composer opens, and the one the person
 * chose. Without `load` (the guide's sample composer) or when the agents cannot be read, the menu
 * is off and the server plans with its default.
 */
export function usePlanAgent(loadAgents: (() => Promise<Agent[]>) | undefined) {
  // Read once: a caller may pass a new function at each render.
  const [load] = useState(() => loadAgents);
  const [state, setState] = useState<PlanAgentState>(load ? { kind: 'loading' } : { kind: 'off' });
  const [chosen, setChosen] = useState<string | null>(null);
  useEffect(() => {
    if (!load) return;
    let active = true;
    void load().then(
      (agents) => {
        if (!active) return;
        const next = planAgentState(agents);
        setState(next);
        if (next.kind === 'ready') setChosen(next.defaultId);
      },
      () => {
        if (active) setState({ kind: 'off' });
      },
    );
    return () => {
      active = false;
    };
  }, [load]);
  return {
    state,
    chosen,
    setChosen,
    /** A request with no card can be sent (see `canSendPlan`). */
    ready: canSendPlan(state, chosen),
    /** The `agentId` a send carries (only one other than the default). */
    agentId: chosenAgentId(state, chosen),
  };
}
