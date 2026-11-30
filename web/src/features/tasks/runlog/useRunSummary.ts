import { useCallback, useEffect } from 'react';
import type { ProjectId } from '../../../shared/api/contracts';
import { authHeaders, projectPath } from '../../../shared/api/http';
import { queryKeys } from '../../../shared/data/core/query-keys';
import { useReadQuery } from '../../../shared/data/react';

/** `state` is `none`, `queued`, `running` or `ended`. */
export interface RunSummary {
  state: string;
  savedSession: boolean;
}

async function fetchRunSummary(projectId: ProjectId, taskId: number): Promise<RunSummary> {
  const response = await fetch(`${projectPath(projectId)}/tasks/${taskId}/run`, {
    cache: 'no-store',
    headers: { Accept: 'application/json', ...authHeaders() },
  });
  const body = (await response.json().catch(() => null)) as Partial<RunSummary> | null;
  if (!response.ok || !body) throw new Error('The run could not be read.');
  return { state: body.state ?? 'none', savedSession: body.savedSession === true };
}

/**
 * The card's run as the footer of the log needs it: whether it is queued or running, and whether a
 * saved session can be resumed. Read again whenever `refreshKey` changes, and by `refresh` (after a
 * start).
 */
export function useRunSummary(
  projectId: ProjectId,
  taskId: number,
  refreshKey: unknown,
): { run: RunSummary | null; refresh: () => void } {
  const query = useReadQuery({
    queryKey: queryKeys.taskRun(projectId, taskId),
    queryFn: () => fetchRunSummary(projectId, taskId),
    changedBy: (event) =>
      event.projectId === projectId &&
      event.changes.some((change) => change.resource === 'task' && change.id === taskId),
  });
  const { refetch } = query;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `refreshKey` only makes the read run again.
  useEffect(() => {
    void refetch({ cancelRefetch: false });
  }, [refreshKey, refetch]);
  const refresh = useCallback(() => void refetch({ cancelRefetch: false }), [refetch]);
  return { run: query.data ?? null, refresh };
}
