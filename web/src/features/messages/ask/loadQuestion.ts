import type { ProjectId } from '../../../shared/api/contracts';
import { getJson, projectPath } from '../../../shared/api/http';

/** The text of one open question: `GET /api/projects/{id}/messages/{questionId}`. */
export async function loadQuestionText(projectId: ProjectId, questionId: string): Promise<string> {
  const message = await getJson<{ question?: { body?: unknown } }>(
    `${projectPath(projectId)}/messages/${encodeURIComponent(questionId)}`,
  );
  const body = message.question?.body;
  if (typeof body !== 'string') throw new TypeError('The message response is not valid.');
  return body;
}
