import { EpicSeriesControl } from './EpicSeriesControl';
import { useEpicSeries } from './useEpicSeries';

/** The series control of one epic, connected to the server. */
export function EpicSeriesPanel({ projectId, epicId }: { projectId: string; epicId: string }) {
  const { series, busy, error, start, stop } = useEpicSeries(projectId, epicId);
  return (
    <EpicSeriesControl
      series={series}
      busy={busy}
      error={error}
      onStart={() => void start()}
      onStop={() => void stop()}
    />
  );
}
