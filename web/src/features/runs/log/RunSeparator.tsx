import { PlayIcon, RotateCcwIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { formatDateTime, formatTime } from '../../../shared/lib/time/formatTime';
import { useUsageText } from '../../../shared/usage/useUsageText';
import type { LogEvent } from './runLogModel';

/** The start of a run as a person reads it: the time, with the day when it is not today. */
function startedAt(ts: string | undefined): string | null {
  if (!ts) return null;
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return null;
  const today = new Date();
  const sameDay =
    date.getFullYear() === today.getFullYear() &&
    date.getMonth() === today.getMonth() &&
    date.getDate() === today.getDate();
  return sameDay ? formatTime(date) : formatDateTime(date, today);
}

/**
 * The line between two runs of the card's one conversation: which run begins, whether it picked
 * up the session before it, when it began, and how it ended (or that it is going).
 */
export function RunSeparator({ event, running }: { event: LogEvent; running: boolean }) {
  const { t } = useTranslation();
  const usageText = useUsageText();
  const boundary = event.boundary;
  if (!boundary) return null;
  const outcome = (() => {
    if (running) return t('runLog.runOutcome.running');
    if (boundary.stopped) return t('runLog.runOutcome.stopped');
    if (boundary.exitCode === undefined) return t('runLog.runOutcome.interrupted');
    if (boundary.exitCode === 0) return t('runLog.runOutcome.finished');
    return t('runLog.runOutcome.failed', { code: boundary.exitCode });
  })();
  const Icon = boundary.resumed ? RotateCcwIcon : PlayIcon;
  const parts = [
    t('runLog.runNumber', { run: boundary.run }),
    boundary.resumed ? t('runLog.runResumed') : null,
    startedAt(boundary.startedAt ?? event.ts),
    outcome,
    // A run that is going shows its usage once there is some; one that ended says when there is none.
    boundary.usage ? usageText.headline(boundary.usage) : running ? null : t('usage.notRecorded'),
  ].filter((part): part is string => part !== null);
  const failed = !running && !boundary.stopped && (boundary.exitCode ?? 0) !== 0;
  return (
    <div
      className="flex items-center gap-3 text-xs text-muted-foreground"
      data-seq={event.seq}
      data-kind="run_boundary"
      data-resumed={boundary.resumed || undefined}
    >
      <span aria-hidden="true" className="h-px flex-1 bg-border" />
      <span
        className={
          failed
            ? 'inline-flex max-w-full items-center gap-1.5 rounded-full border border-destructive/40 px-2.5 py-1 text-destructive'
            : 'inline-flex max-w-full items-center gap-1.5 rounded-full border border-border bg-muted px-2.5 py-1'
        }
      >
        <Icon aria-hidden="true" className="size-3.5 shrink-0" />
        <span className="min-w-0 break-words">{parts.join(' · ')}</span>
      </span>
      <span aria-hidden="true" className="h-px flex-1 bg-border" />
    </div>
  );
}
