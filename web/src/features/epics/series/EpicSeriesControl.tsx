import { PlayIcon, SquareIcon } from 'lucide-react';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { EpicSeries } from './seriesApi';
import './series.css';

/** The one line that says where the series stands, or why it stopped. */
export function seriesNote(series: EpicSeries, t: TFunction): string | null {
  if (series.state === 'running') {
    const active = series.activeTaskIds[0];
    if (active !== undefined) return t('epic.seriesRunning', { id: active });
    if (series.waitingForSlot) return t('epic.seriesWaitingSlot');
    if (series.nextTaskId !== null) return t('epic.seriesNext', { id: series.nextTaskId });
    return t('epic.seriesWorking');
  }
  const stop = series.stop;
  if (series.state !== 'stopped' || stop === null) return null;
  return t(`epic.seriesStopped.${stop.kind}`, {
    id: stop.taskId ?? '',
    defaultValue: stop.message,
  });
}

/**
 * The control of an epic's series: one button that runs the epic's Todo cards in wave order
 * (nothing asks again), the same button stopping the whole series while it runs, and one line
 * with the card that runs or is next, or the reason the series stopped. It extends the progress
 * table instead of adding a screen.
 */
export function EpicSeriesControl({
  series,
  busy,
  error,
  onStart,
  onStop,
}: {
  series: EpicSeries;
  busy: boolean;
  error: string | null;
  onStart: () => void;
  onStop: () => void;
}) {
  const { t } = useTranslation();
  const running = series.state === 'running';
  const note = error !== null ? error || t('epic.seriesFailed') : seriesNote(series, t);
  const label = running
    ? t('epic.seriesStop')
    : series.state === 'stopped' && series.stop?.kind !== 'nothing_left'
      ? t('epic.seriesContinue')
      : t('epic.seriesStart');
  const Icon = running ? SquareIcon : PlayIcon;
  return (
    <div className="epic-series" data-series-state={series.state}>
      <Button
        type="button"
        size="s"
        variant={running ? 'outline' : 'default'}
        disabled={busy}
        onClick={running ? onStop : onStart}
      >
        <Icon aria-hidden="true" />
        {label}
      </Button>
      {note && (
        <span
          role="status"
          className="epic-series__note"
          data-stop-kind={series.stop?.kind ?? undefined}
        >
          {note}
        </span>
      )}
    </div>
  );
}
