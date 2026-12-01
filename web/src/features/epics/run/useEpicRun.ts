import { useCallback, useEffect, useState } from 'react';
import { type EpicRun, NO_RUN, fetchRun } from '../../../shared/api/epicRun';

const POLL_MS = 3000;

/**
 * The run of an epic, refreshed while it goes. The run itself starts from the "Run epic" button
 * of a card, and stops from its log.
 */
export function useEpicRun(projectId: string, epicId: string): EpicRun {
  const [run, setRun] = useState<EpicRun>(NO_RUN);
  const refresh = useCallback(async () => {
    const result = await fetchRun(projectId, epicId);
    if ('run' in result) setRun(result.run);
  }, [projectId, epicId]);
  useEffect(() => {
    if (projectId) void refresh();
  }, [projectId, refresh]);
  const running = run.state === 'running';
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(timer);
  }, [running, refresh]);
  return run;
}
