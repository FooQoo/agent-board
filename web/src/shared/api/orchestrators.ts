import { i18n } from '../i18n';
import { authHeaders, getJson, projectPath } from './http';
import { writeFailure } from './writeErrors';
import { postTask } from './write';
import { headerName } from '../brand';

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
  const response = await fetch(`${base(projectId)}/${encodeURIComponent(id)}`, {
    method: 'DELETE',
    headers: {
      ...authHeaders(),
      [headerName('language')]: i18n.resolvedLanguage === 'ja' ? 'ja' : 'en',
    },
  });
  if (!response.ok) {
    throw writeFailure(`Request failed (${response.status})`, response.status, null, null);
  }
}
