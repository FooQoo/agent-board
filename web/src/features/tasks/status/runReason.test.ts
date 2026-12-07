import { describe, expect, it } from 'vitest';
import type { RunStateInfo } from '../../../shared/model/types';
import { hasRunReason } from '../../../shared/model/cardStatus';
import { clockText, runReasonText } from './runReason';

const info = (patch: Partial<RunStateInfo>): RunStateInfo => ({
  state: 'paused',
  reason: 'stopped_by_person',
  since: null,
  retryAt: null,
  startable: true,
  source: 'scheduler',
  ...patch,
});

describe('hasRunReason', () => {
  it('shows a reason the scheduler gave', () => {
    expect(hasRunReason(info({}))).toBe(true);
  });

  it('shows nothing for a card that has not run, waits for an answer, or comes from the file', () => {
    expect(hasRunReason(undefined)).toBe(false);
    expect(hasRunReason(info({ reason: 'not_run' }))).toBe(false);
    expect(hasRunReason(info({ reason: 'awaiting_answer' }))).toBe(false);
    expect(hasRunReason(info({ source: 'stored' }))).toBe(false);
    expect(hasRunReason(info({ reason: null }))).toBe(false);
  });
});

describe('clockText', () => {
  it('shows only the time for today and the date for another day', () => {
    const now = new Date(2026, 11, 1, 9, 0);
    expect(clockText(new Date(2026, 11, 1, 14, 5).toISOString(), now)).toBe('14:05');
    expect(clockText(new Date(2026, 11, 2, 14, 5).toISOString(), now)).toBe('12/02 14:05');
  });
});

describe('runReasonText', () => {
  const t = ((key: string, values: Record<string, string>) =>
    `${key}|${values.time}|${values.detail}`) as never;

  it('passes the time and the denied operation to the phrase', () => {
    const retryAt = new Date(2026, 11, 1, 14, 5).toISOString();
    expect(runReasonText(t, info({ reason: 'denied', detail: 'Bash(delete)' }))).toBe(
      'runReason.denied||Bash(delete)',
    );
    const text = runReasonText(t, info({ reason: 'rate_limited', retryAt }));
    expect(text).toMatch(/^runReason\.rate_limited\|.*14:05\|$/);
  });

  it('gives nothing for a state without a reason to show', () => {
    expect(runReasonText(t, info({ reason: 'not_run' }))).toBeNull();
  });
});
