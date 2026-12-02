const pad = (n: number): string => String(n).padStart(2, '0');

/** Local time as `HH:mm`. */
export function formatTime(date: Date): string {
  return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** Local day as `MM/DD`. */
export function formatDay(date: Date): string {
  return `${pad(date.getMonth() + 1)}/${pad(date.getDate())}`;
}

/**
 * The one date and time format of the web UI, in the viewer's time zone: `MM/DD HH:mm`, with the
 * year before it (`YYYY/MM/DD HH:mm`) for a time not in the current year. A value that is not a date
 * is returned as it was written.
 */
export function formatDateTime(value: string | Date, now: Date = new Date()): string {
  const date = typeof value === 'string' ? new Date(value) : value;
  if (Number.isNaN(date.getTime())) return typeof value === 'string' ? value : '';
  const year = date.getFullYear() === now.getFullYear() ? '' : `${date.getFullYear()}/`;
  return `${year}${formatDay(date)} ${formatTime(date)}`;
}
