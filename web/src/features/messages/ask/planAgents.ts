import type { Agent } from '../../../shared/model/agents';

/** The number of an agent ID (`A-<n>`), for ordering agents as the server does. */
function idNumber(id: string): number {
  const match = /^A-(\d+)$/.exec(id);
  return match ? Number(match[1]) : Number.MAX_SAFE_INTEGER;
}

/**
 * The agent that plans a request when the person chooses none: the first live agent, by ID, with
 * the planning role, as the server picks it. `null` when no agent has the role.
 */
export function planningDefault(agents: readonly Agent[]): Agent | null {
  return (
    agents
      .filter((agent) => agent.archivedAt === null && agent.roles.planning)
      .sort((a, b) => idNumber(a.id) - idNumber(b.id))[0] ?? null
  );
}

/** The agents the menu offers: the live ones with a tool, in ID order. */
export function planAgentOptions(agents: readonly Agent[]): Agent[] {
  return agents
    .filter((agent) => agent.archivedAt === null && agent.tool !== null)
    .sort((a, b) => idNumber(a.id) - idNumber(b.id));
}

/** What the composer knows about the agent that plans a request with no card. */
export type PlanAgentState =
  /** No menu: the composer has no project (the guide) or the agents could not be read. */
  | { kind: 'off' }
  | { kind: 'loading' }
  | {
      kind: 'ready';
      options: Agent[];
      /** The planning default, when it has a tool; it is what the menu starts on. */
      defaultId: string | null;
      /** Why the default cannot plan, when it cannot: no agent has the role, or it has no tool. */
      missing: 'role' | 'tool' | null;
    };

/** The menu's state for the agents of the project. */
export function planAgentState(agents: readonly Agent[]): PlanAgentState {
  const fallback = planningDefault(agents);
  const options = planAgentOptions(agents);
  const runnable = fallback !== null && fallback.tool !== null;
  return {
    kind: 'ready',
    options,
    defaultId: runnable ? fallback.id : null,
    missing: fallback === null ? 'role' : runnable ? null : 'tool',
  };
}

/**
 * Whether a request with no card can be sent. Only a project where no agent has the planning role
 * holds it until an agent is chosen. A default without a tool lets it go, and the server answers with
 * the reason, as it does for any agent that cannot start; the menu says the same beforehand.
 */
export function canSendPlan(state: PlanAgentState, chosen: string | null): boolean {
  return state.kind !== 'ready' || chosen !== null || state.missing !== 'role';
}

/**
 * The `agentId` a send carries: only an agent other than the planning default. Leaving the menu on
 * the default sends none, so the server plans with its default and the cards keep the agent they
 * are made with.
 */
export function chosenAgentId(state: PlanAgentState, chosen: string | null): string | undefined {
  if (state.kind !== 'ready' || chosen === null || chosen === state.defaultId) return undefined;
  return chosen;
}
