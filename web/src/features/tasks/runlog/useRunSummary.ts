import type { AgentLimit } from '../detail/runApi';
import { useCallback, useEffect } from 'react';
import type { ProjectId } from '../../../shared/api/contracts';
import { authHeaders } from '../../../shared/api/http';
import { queryKeys } from '../../../shared/data/core/query-keys';
import { useReadQuery } from '../../../shared/data/react';
import { ownerPath } from './runLogApi';

/** `state` is `none`, `queued`, `running` or `ended`. */
export interface RunSummary {
  state: string;
  savedSession: boolean;
  agentLimit?: AgentLimit;
  /** The card before this one in its epic that is not done, which keeps it from running yet. */
  orderBlockedBy?: number | null;
  /** The agent that runs the card now. */
  agentId?: string | null;
  /** Why the run is in its state: a code of the run state's reasons. */
  reason?: string | null;
  /** A request's plan: why the answers to its questions could not resume it; absent otherwise. */
  answersBlocked?: string | null;
}

async function fetchRunSummary(
  projectId: ProjectId,
  taskId: number,
  requestId?: string,
  epicId?: string,
): Promise<RunSummary> {
  // An epic's `…/run` is the epic's run control; the footer of its log reads `…/run/summary`.
  const suffix = epicId === undefined ? '/run' : '/run/summary';
  const response = await fetch(`${ownerPath(projectId, { taskId, requestId, epicId })}${suffix}`, {
    cache: 'no-store',
    headers: { Accept: 'application/json', ...authHeaders() },
  });
  const body = (await response.json().catch(() => null)) as Partial<RunSummary> | null;
  if (!response.ok || !body) throw new Error('The run could not be read.');
  return {
    state: body.state ?? 'none',
    savedSession: body.savedSession === true,
    agentLimit: body.agentLimit,
    orderBlockedBy: typeof body.orderBlockedBy === 'number' ? body.orderBlockedBy : null,
    agentId: typeof body.agentId === 'string' ? body.agentId : null,
    reason: typeof body.reason === 'string' ? body.reason : null,
    ...(typeof body.answersBlocked === 'string' && { answersBlocked: body.answersBlocked }),
  };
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
  requestId?: string,
  epicId?: string,
  enabled = true,
): { run: RunSummary | null; refresh: () => void } {
  let queryKey: readonly unknown[] = queryKeys.taskRun(projectId, taskId);
  if (epicId !== undefined) queryKey = queryKeys.epicRun(projectId, epicId);
  else if (requestId !== undefined) queryKey = queryKeys.requestRun(projectId, requestId);
  const query = useReadQuery({
    queryKey,
    queryFn: () => fetchRunSummary(projectId, taskId, requestId, epicId),
    enabled,
    changedBy: (event) =>
      event.projectId === projectId &&
      // Any card's change can finish the card that comes first in the epic's order. A request's
      // or an epic's run is read again with its log and by `refresh`.
      requestId === undefined &&
      epicId === undefined &&
      event.changes.some((change) => change.resource === 'task'),
  });
  const { refetch } = query;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `refreshKey` only makes the read run again.
  useEffect(() => {
    if (enabled) void refetch({ cancelRefetch: false });
  }, [enabled, refreshKey, refetch]);
  const refresh = useCallback(() => {
    if (enabled) void refetch({ cancelRefetch: false });
  }, [enabled, refetch]);
  return { run: enabled ? (query.data ?? null) : null, refresh };
}
