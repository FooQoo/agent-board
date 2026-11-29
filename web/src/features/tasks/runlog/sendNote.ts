import type { ProjectId } from '../../../shared/api/contracts';
import { authHeaders, projectPath } from '../../../shared/api/http';
import { i18n } from '../../../shared/i18n';

/** The longest note the server keeps, in characters. */
export const NOTE_LIMIT = 20_000;

/**
 * Sends a note to a card: `POST …/messages/requests` with the card as its target. For a card whose
 * run is live the server types it into the session. Resolves to `null` when the note was stored,
 * else the server's reason, or an empty string when it gave none.
 */
export async function sendNote(
  projectId: ProjectId,
  taskId: number,
  text: string,
): Promise<string | null> {
  const form = new FormData();
  form.append('text', text);
  form.append('targetTaskId', String(taskId));
  try {
    const response = await fetch(`${projectPath(projectId)}/messages/requests`, {
      method: 'POST',
      headers: {
        ...authHeaders(),
        'X-Rap-Language': i18n.resolvedLanguage === 'ja' ? 'ja' : 'en',
      },
      body: form,
    });
    if (response.ok) return null;
    const body = (await response.json().catch(() => null)) as {
      error?: string | { message?: string; reason?: string };
    } | null;
    const error = body?.error;
    if (typeof error === 'string') return error;
    return error?.reason ?? error?.message ?? '';
  } catch {
    return '';
  }
}
