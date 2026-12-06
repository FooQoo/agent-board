import { refusalOf } from '../../../shared/api/errors';
import { projectPath, writeJson } from '../../../shared/api/http';

const runPath = (projectId: string, requestId: string) =>
  `${projectPath(projectId)}/messages/${encodeURIComponent(requestId)}/run`;

const post = (url: string, body: unknown): Promise<string | null> =>
  refusalOf(writeJson('POST', url, body));

/**
 * Continues the planning run of a request: `POST …/messages/{id}/run`. `agentId` is the agent a
 * person chose when it is not the one that ran it (it then starts a new session with the earlier
 * run logs), and `note` is a message from the person (typed into the live session, or the stopped
 * session is resumed with it). Resolves to `null` when it was accepted, else the server's reason,
 * or an empty string when it gave none.
 */
export function resumeRequestRun(
  projectId: string,
  requestId: string,
  options: { agentId?: string; note?: string } = {},
): Promise<string | null> {
  return post(runPath(projectId, requestId), {
    ...(options.agentId ? { agentId: options.agentId } : {}),
    ...(options.note ? { note: options.note } : {}),
  });
}

/** Stops the planning run of a request: `POST …/messages/{id}/run/stop`; resolves like `resumeRequestRun`. */
export function stopRequestRun(projectId: string, requestId: string): Promise<string | null> {
  return post(`${runPath(projectId, requestId)}/stop`, {});
}
