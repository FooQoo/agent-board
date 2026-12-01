// Parser of the `runState` of a Summary task: why a card the board runs is in its run state.
import type { RunStateInfo } from '../../api/contracts';
import { bool, exact, nullableStr, oneOf, str } from './guards';

const RUN_STATES = ['idle', 'running', 'paused'] as const;
const RUN_REASONS = [
  'not_run',
  'queued',
  'slot_wait',
  'workspace_wait',
  'awaiting_answer',
  'stopped_by_person',
  'retry_wait',
  'rate_limited',
  'auth_required',
  'failed',
  'ended_unmet',
  'denied',
  'stalled',
] as const;
const RUN_SOURCES = ['stored', 'scheduler'] as const;

export function parseRunState(value: unknown, field: string): RunStateInfo {
  const r = exact(
    value,
    field,
    ['state', 'reason', 'since', 'retryAt', 'startable', 'source'],
    ['detail'],
  );
  const info: RunStateInfo = {
    state: oneOf(r.state, `${field}.state`, RUN_STATES),
    reason: r.reason === null ? null : oneOf(r.reason, `${field}.reason`, RUN_REASONS),
    since: nullableStr(r.since, `${field}.since`),
    retryAt: nullableStr(r.retryAt, `${field}.retryAt`),
    startable: bool(r.startable, `${field}.startable`),
    source: oneOf(r.source, `${field}.source`, RUN_SOURCES),
  };
  if (r.detail !== undefined) info.detail = str(r.detail, `${field}.detail`);
  return info;
}
