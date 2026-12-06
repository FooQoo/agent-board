import { getJson, projectPath, request } from './http';
import { postTask } from './write';

/** An approved chat that works the board as an orchestrator. */
export interface Orchestrator {
  id: string;
  tool: 'claude-code' | 'codex';
  workingFolder: string;
  sessionLabel: string;
  approvedVia: 'phone' | 'local' | null;
  approvedAt: string | null;
  lastActivityAt: string;
}

const base = (projectId: string) => `${projectPath(projectId)}/orchestrators`;

export async function loadOrchestrators(projectId: string): Promise<Orchestrator[]> {
  const { orchestrators } = await getJson<{ orchestrators: Orchestrator[] }>(base(projectId));
  return orchestrators;
}

/** A person's one tap on an approval message: approve or deny the chat's request. */
export async function answerOrchestratorRequest(
  projectId: string,
  id: string,
  answer: 'approve' | 'deny',
): Promise<void> {
  await postTask(`${base(projectId)}/requests/${encodeURIComponent(id)}/${answer}`, {});
}

export async function revokeOrchestrator(projectId: string, id: string): Promise<void> {
  await request(`${base(projectId)}/${encodeURIComponent(id)}`, { method: 'DELETE' });
}
