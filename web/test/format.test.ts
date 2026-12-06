// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { formatDateTime, formatDay, formatTime } from '../src/shared/lib/time/formatTime';

describe('formatDateTime', () => {
  const now = new Date('2026-12-02T12:00:00Z');

  it('formats a time of this year as local MM/DD HH:mm', () => {
    expect(formatDateTime('2026-10-02T01:08:00Z', now)).toBe('10/02 01:08');
  });

  it('zero-pads month, day, hour and minute', () => {
    expect(formatDateTime('2026-01-05T03:04:00Z', now)).toBe('01/05 03:04');
  });

  it('adds the year to a time that is not in the current year', () => {
    expect(formatDateTime('2025-12-31T23:59:00Z', now)).toBe('2025/12/31 23:59');
    expect(formatDateTime('2027-01-01T00:00:00Z', now)).toBe('2027/01/01 00:00');
  });

  it('takes a Date as well, and uses the current time by default', () => {
    expect(formatDateTime(new Date('2026-10-02T01:08:00Z'), now)).toBe('10/02 01:08');
    const year = new Date().getFullYear();
    expect(formatDateTime(new Date(year, 0, 2, 3, 4))).toBe('01/02 03:04');
  });

  it('returns a value that is not a date as it was written', () => {
    expect(formatDateTime('soon', now)).toBe('soon');
  });
});

describe('formatDay', () => {
  it('formats a date as local MM/DD', () => {
    expect(formatDay(new Date('2026-01-05T03:04:00Z'))).toBe('01/05');
  });
});

describe('formatTime', () => {
  it('formats a date as local HH:mm', () => {
    expect(formatTime(new Date('2026-10-02T10:42:00Z'))).toBe('10:42');
    expect(formatTime(new Date('2026-10-02T09:05:00Z'))).toBe('09:05');
  });
});
