import { projectPath } from '@/shared/api/http';
import { postTask } from '@/shared/api/write';

/** A person's one tap on an approval message: approve or deny the chat's request. */
export async function answerOrchestratorRequest(
  projectId: string,
  id: string,
  answer: 'approve' | 'deny',
): Promise<void> {
  await postTask(
    `${projectPath(projectId)}/orchestrators/requests/${encodeURIComponent(id)}/${answer}`,
    {},
  );
}
