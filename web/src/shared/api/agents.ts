import { getJson, projectPath } from './http';

/** The AI tools an agent can run its tasks with, spelled as the server stores them. */
export const AGENT_TOOLS = ['codex', 'claude-code'] as const;
/** A built-in tool, or `external:<id>` of a provider registered in `providers.json`. */
export type AgentTool = (typeof AGENT_TOOLS)[number] | `external:${string}`;

/** The roles an agent can take; both off means it has no role and is never a default. */
export interface AgentRoles {
  planning: boolean;
  execution: boolean;
}

export interface Agent {
  id: string;
  name: string;
  roles: AgentRoles;
  /** The tool that runs this agent's tasks; `null` while none is chosen. */
  tool: AgentTool | null;
  /** The agent plans a request when none is chosen. */
  isPlanningDefault: boolean;
  /** The agent runs a card that names none. */
  isExecutionDefault: boolean;
  archivedAt: string | null;
  connection: { id: string } | null;
}

export const agentsPath = (projectId: string) => `${projectPath(projectId)}/agents`;
export async function loadAgents(projectId: string): Promise<Agent[]> {
  const { agents } = await getJson<{ agents: Agent[] }>(agentsPath(projectId));
  return agents.filter((agent) => agent.archivedAt === null);
}
