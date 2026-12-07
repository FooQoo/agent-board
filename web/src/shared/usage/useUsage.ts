import { useCallback, useEffect } from 'react';
import { queryKeys } from '../data/core/query-keys';
import { useReadQuery } from '../data/react';
import type { ProjectId } from '../model/types';
import type { EpicUsage, TaskUsage } from './types';
import { readEpicUsage, readTaskUsage } from './usageApi';

export type UsageState<T> =
  | { status: 'loading' }
  | { status: 'error' }
  | { status: 'ready'; data: T; refreshFailed: boolean };

function useUsageRead<T>(
  queryKey: readonly unknown[],
  queryFn: () => Promise<T>,
  refreshKey: unknown,
  enabled: boolean,
): UsageState<T> & { retry: () => void } {
  const query = useReadQuery({ queryKey, queryFn, enabled });
  const { refetch } = query;
  // A read that is running is joined, so the first opening is not read twice.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `refreshKey` only makes the read run again.
  useEffect(() => {
    if (enabled) void refetch({ cancelRefetch: false });
  }, [enabled, refreshKey, refetch]);
  const retry = useCallback(() => void refetch({ cancelRefetch: false }), [refetch]);
  if (query.data !== undefined)
    return { status: 'ready', data: query.data, refreshFailed: query.isError, retry };
  return { status: query.isError ? 'error' : 'loading', retry };
}

/**
 * Reads a card's usage while `enabled` (its tab is shown), and again when `refreshKey` changes (the
 * number of history entries: a run that ends adds one). A failed refresh keeps what was shown.
 */
export function useTaskUsage(
  projectId: ProjectId,
  taskId: number,
  refreshKey: unknown,
  enabled = true,
) {
  return useUsageRead<TaskUsage>(
    queryKeys.taskUsage(projectId, taskId),
    () => readTaskUsage(projectId, taskId),
    refreshKey,
    enabled,
  );
}

/** Reads an epic's usage while `enabled`, and again when `refreshKey` changes. */
export function useEpicUsage(
  projectId: ProjectId,
  epicId: string,
  refreshKey: unknown,
  enabled = true,
) {
  return useUsageRead<EpicUsage>(
    queryKeys.epicUsage(projectId, epicId),
    () => readEpicUsage(projectId, epicId),
    refreshKey,
    enabled,
  );
}
