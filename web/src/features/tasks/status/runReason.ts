import type { TFunction } from 'i18next';
import type { RunStateInfo } from '../../../shared/model/types';
import { hasRunReason } from '../../../shared/model/cardStatus';
import { formatDateTime, formatTime } from '../../../shared/lib/time/formatTime';

/** `HH:mm` for a time today and the shared date and time format for another day, in the viewer's time zone. */
export function clockText(iso: string, now: Date = new Date()): string {
  const d = new Date(iso);
  const today =
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate();
  return today ? formatTime(d) : formatDateTime(d, now);
}

/** The reason as a short phrase, with the retry time and the denied operation filled in. */
export function runReasonText(t: TFunction, info: RunStateInfo): string | null {
  if (!hasRunReason(info) || info.reason === null) return null;
  return t(`runReason.${info.reason}`, {
    time: info.retryAt ? clockText(info.retryAt) : '',
    detail: info.detail ?? '',
  });
}
