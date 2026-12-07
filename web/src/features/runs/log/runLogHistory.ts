import type { Usage } from '../../../shared/usage/types';
import type { LogEvent, RunBoundary, RunLogState } from './runLogModel';
import { ENDED_LOG } from './runLogSamples';

/** The first number of the events of run `run` in a card's whole log; a run holds fewer than this. */
const STRIDE = 1_000_000;

interface RunSpec {
  run: number;
  startedAt: string;
  resumed: boolean;
  exitCode?: number;
  stopped?: boolean;
  /** What the provider reported; absent when it reported nothing. */
  usage?: Usage;
  /** What the agent said in this run. */
  said: string;
}

/** One run of the card: its separator, then a short turn with a tool call. */
function runEvents(spec: RunSpec): LogEvent[] {
  const base = spec.run * STRIDE;
  const boundary: RunBoundary = {
    workId: 100 + spec.run,
    run: spec.run,
    startedAt: spec.startedAt,
    resumed: spec.resumed,
    stopped: spec.stopped ?? false,
    ...(spec.usage === undefined ? {} : { usage: spec.usage }),
    ...(spec.exitCode === undefined ? {} : { exitCode: spec.exitCode }),
  };
  return [
    { seq: base, ts: spec.startedAt, kind: 'status', status: 'run_boundary', boundary },
    { seq: base + 1, ts: spec.startedAt, kind: 'status', status: 'turn_started' },
    { seq: base + 2, ts: spec.startedAt, kind: 'assistant_text', text: spec.said },
    {
      seq: base + 3,
      ts: spec.startedAt,
      kind: 'tool_call',
      tool: {
        id: `h${spec.run}`,
        name: 'Bash',
        input: 'pnpm --dir web test',
        inputTruncated: false,
      },
    },
    {
      seq: base + 4,
      ts: spec.startedAt,
      kind: 'tool_result',
      result: {
        toolId: `h${spec.run}`,
        output: spec.exitCode === 1 ? '1 test failed' : 'all tests passed',
        truncated: false,
        totalBytes: 16,
        isError: spec.exitCode === 1,
      },
    },
    { seq: base + 5, ts: spec.startedAt, kind: 'status', status: 'turn_ended' },
  ];
}

const FIRST: RunSpec = {
  run: 1,
  startedAt: '2026-11-28T09:00:00Z',
  resumed: false,
  exitCode: 0,
  usage: {
    tokens: {
      input: 8200,
      output: 2100,
      cacheRead: 41000,
      cacheWrite: 3300,
      thought: 0,
      total: 54600,
    },
    costs: [{ amount: 0.42, currency: 'USD' }],
    recordedAttempts: 1,
    unrecordedAttempts: 0,
  },
  said: 'I added the endpoint and its test. The first run ended here.',
};
const SECOND: RunSpec = {
  run: 2,
  startedAt: '2026-11-29T13:30:00Z',
  resumed: true,
  exitCode: 1,
  said: 'Picking up where the session stopped: the test for the empty case fails.',
};
const THIRD: RunSpec = {
  run: 3,
  startedAt: '2026-11-30T09:45:00Z',
  resumed: true,
  exitCode: 0,
  usage: {
    tokens: { input: 5100, output: 1700, cacheRead: 0, cacheWrite: 0, thought: 0, total: 6800 },
    costs: [],
    recordedAttempts: 1,
    unrecordedAttempts: 0,
  },
  said: 'I fixed the empty case, and the suite passes now.',
};

/** Three runs of one card read as one conversation: the second and the third resumed the session. */
export const HISTORY_EVENTS: LogEvent[] = [FIRST, SECOND, THIRD].flatMap(runEvents);
/** What the first snapshot holds: the newest run and the one before it. */
export const NEWEST_TWO_EVENTS: LogEvent[] = [SECOND, THIRD].flatMap(runEvents);

export const HISTORY_LOG: RunLogState = {
  ...ENDED_LOG,
  workId: 103,
  events: HISTORY_EVENTS,
  nextSeq: 3 * STRIDE + 6,
};
export const HISTORY_LOG_WITH_EARLIER: RunLogState = {
  ...HISTORY_LOG,
  events: NEWEST_TWO_EVENTS,
  earlierRuns: 1,
};
/** A card that never ran: the log is empty and the footer offers Run. */
export const NEVER_RAN_LOG: RunLogState = {
  ...ENDED_LOG,
  workId: null,
  events: [],
  nextSeq: 0,
  end: null,
};
