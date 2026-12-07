import type { ProjectId } from './types';
import { projectPath, sendForm } from '../api/http';
import { postTask } from '../api/write';

/**
 * Sends a request or a note to the agents: `POST /api/projects/{id}/messages/requests` with a
 * multipart form. Resolves to the JSON the server answers; a refusal rejects with an `HttpError`.
 */
export function postMessageRequest<T>(projectId: ProjectId, form: FormData): Promise<T> {
  return sendForm<T>('POST', `${projectPath(projectId)}/messages/requests`, form);
}

/** Takes back a request that no agent has picked up yet. */
export async function withdrawMessage(projectId: ProjectId, messageId: string) {
  return postTask<{ request: unknown }>(
    `${projectPath(projectId)}/messages/${encodeURIComponent(messageId)}/withdraw`,
    {},
  );
}
