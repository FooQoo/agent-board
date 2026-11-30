import { useEffect } from 'react';
import type { ProjectId } from '../../../shared/api/contracts';
import { authHeaders, projectPath } from '../../../shared/api/http';
import { queryKeys } from '../../../shared/data/core/query-keys';
import { useReadQuery } from '../../../shared/data/react';

interface RunSummary {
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
 * What a note does while the run is not live, from the card's run state: a run that is queued or
 * running but not live (it is Codex started before the server, or its input is closed) leaves the
 * note for the agent's next step; a run that has ended with a saved session is resumed by it.
 * Read again whenever `refreshKey` changes.
 */
export function useIdleSend(
  projectId: ProjectId,
  taskId: number,
  refreshKey: unknown,
): 'resume' | 'queue' | null {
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
  const run = query.data;
  if (!run) return null;
  if (run.state === 'queued' || run.state === 'running') return 'queue';
  return run.savedSession ? 'resume' : null;
}
