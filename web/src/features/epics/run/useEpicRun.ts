import { useCallback, useEffect, useState } from 'react';
import {
  type EpicRun,
  NO_RUN,
  fetchRun,
  setEpicAgent,
  startRun,
  stopRun,
} from '../../../shared/api/epicRun';

const POLL_MS = 3000;

/** The run of an epic, refreshed while it goes, with the actions of its control. */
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
  const act = useCallback(async (call: () => ReturnType<typeof startRun>) => {
    setBusy(true);
    setError(null);
    const result = await call();
    if ('run' in result) setRun(result.run);
    else setError(result.error);
    setBusy(false);
  }, []);
  return {
    run,
    busy,
    error,
    start: () => act(() => startRun(projectId, epicId)),
    stop: () => act(() => stopRun(projectId, epicId)),
    chooseAgent: (agentId: string | null) => act(() => setEpicAgent(projectId, epicId, agentId)),
  };
}
