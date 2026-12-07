import type { ProjectId } from '@/shared/api/contracts';
import { fetchMessage } from './api';
import { useMessageDetail } from './useMessageDetail';

/** Whether the plan of a request waits for the answer to a question it left. */
export function useAwaitingAnswer(projectId: ProjectId, requestId: string): boolean {
  const { detail } = useMessageDetail(fetchMessage, projectId, requestId);
  return detail?.planning?.state === 'awaiting';
}
