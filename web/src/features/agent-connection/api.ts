import { postTask, writeJson } from '../../shared/api/write';
import { agentsPath, type Agent } from '../../shared/api/agents';

const agentPath = (projectId: string, agentId: string) =>
  `${agentsPath(projectId)}/${encodeURIComponent(agentId)}`;

/** The fields a person edits; a `null` tool is left out, so the stored tool stays as it is. */
export type AgentInput = Pick<Agent, 'name' | 'role' | 'tool'>;

export async function saveAgent(projectId: string, agent: AgentInput, id?: string): Promise<Agent> {
  const path = id ? agentPath(projectId, id) : agentsPath(projectId);
  const { tool, ...fields } = agent;
  const body = tool ? { ...fields, tool } : fields;
  const result = await writeJson<{ agent: Agent }>(id ? 'PATCH' : 'POST', path, body);
  return result.agent;
}

export async function prepareDefaultAgent(projectId: string): Promise<void> {
  await postTask(`${agentsPath(projectId)}/default`, {});
}
