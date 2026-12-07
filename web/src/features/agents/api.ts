import { postTask } from '../../shared/api/write';
import { writeJson } from '../../shared/api/http';
import { HttpError } from '../../shared/api/errors';
import { agentsPath, type Agent } from '../../shared/model/agents';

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

/** Creates the first agent, with both roles, for a project that has none. */
export async function prepareFirstAgent(projectId: string): Promise<void> {
  await postTask(`${agentsPath(projectId)}/first`, {});
}

/** The server's reason for a refused write, so the person sees why; `null` for anything else. */
export function refusalReason(error: unknown): string | null {
  return error instanceof HttpError && error.code !== null ? error.message : null;
}
