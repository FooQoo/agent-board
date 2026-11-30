import { useCallback, useEffect } from 'react';
import type { ProjectId } from '../../../shared/api/contracts';
import { queryKeys } from '../../../shared/data/core/query-keys';
import { useReadQuery } from '../../../shared/data/react';
import { type TaskNote, fetchTaskNotes } from './taskNotes';

/** How often the notes are read again while the run is live (a delivery is not announced). */
const LIVE_POLL_MS = 5000;
const NONE: TaskNote[] = [];

/**
 * The notes of a card with their delivery state. They are read again when the card or the project's
 * messages change, when `refreshKey` changes (a note reached the log), every few seconds while the
 * run is live, and when `refresh` is called (a note was just sent).
 */
export function useTaskNotes(
  projectId: ProjectId,
  taskId: number,
  options: { enabled?: boolean; live?: boolean; refreshKey?: unknown } = {},
): { notes: readonly TaskNote[]; refresh: () => Promise<void> } {
  const { enabled = true, live = false, refreshKey } = options;
  const query = useReadQuery({
    queryKey: queryKeys.taskNotes(projectId, taskId),
    queryFn: () => fetchTaskNotes(projectId, taskId),
    enabled,
    changedBy: (event) =>
      event.projectId === projectId &&
      event.changes.some(
        (change) =>
          change.resource === 'messages' || (change.resource === 'task' && change.id === taskId),
      ),
    refetchIntervalMs: live ? LIVE_POLL_MS : undefined,
  });
  const { refetch } = query;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `refreshKey` only makes the read run again.
  useEffect(() => {
    if (enabled) void refetch({ cancelRefetch: false });
  }, [enabled, refreshKey, refetch]);
  const refresh = useCallback(async () => {
    await refetch({ cancelRefetch: true });
  }, [refetch]);
  return { notes: query.data ?? NONE, refresh };
}
