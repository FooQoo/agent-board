import { useCallback, useEffect, useState } from 'react';
import { type EpicSeries, NO_SERIES, fetchSeries, startSeries, stopSeries } from './seriesApi';

const POLL_MS = 3000;

/** The series of an epic, refreshed while it runs, with the two actions of its control. */
export function useEpicSeries(projectId: string, epicId: string) {
  const [series, setSeries] = useState<EpicSeries>(NO_SERIES);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    const result = await fetchSeries(projectId, epicId);
    if ('series' in result) setSeries(result.series);
  }, [projectId, epicId]);
  useEffect(() => {
    if (projectId) void refresh();
  }, [projectId, refresh]);
  const running = series.state === 'running';
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(timer);
  }, [running, refresh]);
  const act = useCallback(
    async (call: typeof startSeries) => {
      setBusy(true);
      setError(null);
      const result = await call(projectId, epicId);
      if ('series' in result) setSeries(result.series);
      else setError(result.error);
      setBusy(false);
    },
    [projectId, epicId],
  );
  return {
    series,
    busy,
    error,
    start: () => act(startSeries),
    stop: () => act(stopSeries),
  };
}
