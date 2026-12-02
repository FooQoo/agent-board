import { CircleAlertIcon, CircleCheckIcon, CircleOffIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import type { MonitorFreshnessState } from '../contracts';

const icon = {
  loading: <SpinnerIcon />,
  syncing: <SpinnerIcon />,
  fresh: <CircleCheckIcon />,
  stale: <CircleOffIcon />,
  partial: <CircleAlertIcon />,
  error: <CircleOffIcon />,
};
export function Freshness({
  state,
  lastFetchedAt,
  problemCount,
  compact = false,
}: {
  state: MonitorFreshnessState;
  lastFetchedAt: string | null;
  problemCount: number;
  compact?: boolean;
}) {
  const { t } = useTranslation();
  const message =
    state === 'partial'
      ? t('dataLayerMonitor.partial', { problems: problemCount })
      : t(`monitor.freshness.${state}`);
  return (
    <div
      className={`monitor-freshness${compact ? ' monitor-freshness--compact' : ''}`}
      data-state={state}
      role="status"
    >
      {icon[state]}
      <span
        className={
          state === 'loading' || state === 'syncing'
            ? 'visually-hidden'
            : 'monitor-freshness__message'
        }
      >
        {message}
      </span>
      {lastFetchedAt && (
        <span className="monitor-freshness__time">
          {t('monitor.lastFetched', { time: formatDateTime(lastFetchedAt) })}
        </span>
      )}
    </div>
  );
}
