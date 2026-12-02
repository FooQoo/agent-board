const pad = (n: number) => String(n).padStart(2, '0');
const dayOf = (d: Date) => `${pad(d.getMonth() + 1)}/${pad(d.getDate())}`;
const clockOf = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

/**
 * The window as a person reads it, in local time: `11/20 09:00–10:00`. A window that ends on
 * another day names that day too: `11/20 23:30–11/21 00:00`. A time that cannot be read is shown
 * as it was written.
 */
export function windowLabel(from: string, to: string): string {
  const start = new Date(from);
  const end = new Date(to);
  if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime())) return `${from}–${to}`;
  const endText = dayOf(start) === dayOf(end) ? clockOf(end) : `${dayOf(end)} ${clockOf(end)}`;
  return `${dayOf(start)} ${clockOf(start)}–${endText}`;
}
