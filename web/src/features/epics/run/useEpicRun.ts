import { useCallback, useEffect, useState } from 'react';
import { type EpicRun, NO_RUN, fetchRun, setEpicAgent } from '../../../shared/api/epicRun';

const POLL_MS = 3000;

/**
 * The run of an epic, refreshed while it goes, and the choice of its agent. The run itself starts
 * from the "Run epic" button of a card, and stops from its log.
 */
export function useEpicRun(projectId: string, epicId: string) {
  const [run, setRun] = useState<EpicRun>(NO_RUN);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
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
  const chooseAgent = useCallback(
    async (agentId: string | null) => {
      setBusy(true);
      setError(null);
      const result = await setEpicAgent(projectId, epicId, agentId);
      if ('run' in result) setRun(result.run);
      else setError(result.error);
      setBusy(false);
    },
    [projectId, epicId],
  );
  return { run, busy, error, chooseAgent };
}
