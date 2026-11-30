import { getJson, projectPath } from './http';

/** The AI tools an agent can run its tasks with, spelled as the server stores them. */
export const AGENT_TOOLS = ['codex', 'claude-code'] as const;
/** A built-in tool, or `external:<id>` of a provider registered in `providers.json`. */
export type AgentTool = (typeof AGENT_TOOLS)[number] | `external:${string}`;

export interface Agent {
  id: string;
  name: string;
  role: string;
  /** The tool that runs this agent's tasks; `null` while none is chosen. */
  tool: AgentTool | null;
  isDefault: boolean;
  archivedAt: string | null;
  connection: { id: string } | null;
}

export const agentsPath = (projectId: string) => `${projectPath(projectId)}/agents`;
export async function loadAgents(projectId: string): Promise<Agent[]> {
  const { agents } = await getJson<{ agents: Agent[] }>(agentsPath(projectId));
  return agents.filter((agent) => agent.archivedAt === null);
}
