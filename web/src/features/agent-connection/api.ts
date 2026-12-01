import { postTask, writeJson } from '../../shared/api/write';
import { WriteError } from '../../shared/api/writeErrors';
import { agentsPath, type Agent } from '../../shared/api/agents';

const agentPath = (projectId: string, agentId: string) =>
  `${agentsPath(projectId)}/${encodeURIComponent(agentId)}`;

/** The fields a person edits; a `null` tool is left out, so the stored tool stays as it is. */
export type AgentInput = Pick<Agent, 'name' | 'roles' | 'tool'> &
  Partial<Pick<Agent, 'maxSessions'>>;

export async function saveAgent(projectId: string, agent: AgentInput, id?: string): Promise<Agent> {
  const path = id ? agentPath(projectId, id) : agentsPath(projectId);
  const { tool, ...fields } = agent;
  const body = tool ? { ...fields, tool } : fields;
  const result = await writeJson<{ agent: Agent }>(id ? 'PATCH' : 'POST', path, body);
  return result.agent;
}

/** The default agent to set for each role; a role left out keeps its default. */
export interface DefaultsInput {
  planning?: string;
  execution?: string;
}

/** Sets the default of a role and answers the whole list, since the mark moves between agents. */
export async function saveDefaults(projectId: string, defaults: DefaultsInput): Promise<Agent[]> {
  const result = await writeJson<{ agents: Agent[] }>(
    'PUT',
    `${agentsPath(projectId)}/defaults`,
    defaults,
  );
  return result.agents.filter((agent) => agent.archivedAt === null);
}

export async function prepareDefaultAgent(projectId: string): Promise<void> {
  await postTask(`${agentsPath(projectId)}/default`, {});
}

/** The server's reason for a refused write, so the person sees why; `null` for anything else. */
export function refusalReason(error: unknown): string | null {
  return error instanceof WriteError && error.code !== null ? error.message : null;
}
