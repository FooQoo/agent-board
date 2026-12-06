import type { ProjectId } from './contracts';
import { projectPath, sendForm } from './http';

/**
 * Sends a request or a note to the agents: `POST /api/projects/{id}/messages/requests` with a
 * multipart form. Resolves to the JSON the server answers; a refusal rejects with an `HttpError`.
 */
export function postMessageRequest<T>(projectId: ProjectId, form: FormData): Promise<T> {
  return sendForm<T>('POST', `${projectPath(projectId)}/messages/requests`, form);
}
