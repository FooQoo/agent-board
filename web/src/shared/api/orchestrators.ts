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

/**
 * A person's answer to an approval message: approve, or deny the chat's request. A denial may carry
 * a note, which the server records as the choice `other`; without one it is a plain denial.
 */
export async function answerOrchestratorRequest(
  projectId: string,
  id: string,
  answer: 'approve' | 'deny',
  note?: string,
): Promise<void> {
  const body = answer === 'deny' && note !== undefined && note !== '' ? { text: note } : {};
  await postTask(`${base(projectId)}/requests/${encodeURIComponent(id)}/${answer}`, body);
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
