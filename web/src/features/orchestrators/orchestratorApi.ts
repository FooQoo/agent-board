import { getJson, projectPath, request } from '@/shared/api/http';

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

export async function revokeOrchestrator(projectId: string, id: string): Promise<void> {
  await request(`${base(projectId)}/${encodeURIComponent(id)}`, { method: 'DELETE' });
}
