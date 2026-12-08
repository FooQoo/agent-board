import type { LocalNote } from './noteDelivery';
import type { LogEvent, RunLogState } from './runLogModel';
import type { TaskNote } from './taskNotes';

const LONG_OUTPUT = Array.from(
  { length: 24 },
  (_, i) => `src/features/tasks/file${i + 1}.tsx: 1 match`,
).join('\n');

/** A short run: text, a tool call with a long output, a note, a failed call, and the end of a turn. */
export const SAMPLE_EVENTS: LogEvent[] = [
  { seq: 0, ts: '2026-11-30T09:00:00Z', kind: 'status', status: 'started' },
  {
    seq: 1,
    ts: '2026-11-30T09:00:02Z',
    kind: 'assistant_text',
    text: 'I will look for where the run button is drawn, then change its label.',
  },
  {
    seq: 2,
    ts: '2026-11-30T09:00:03Z',
    kind: 'tool_call',
    tool: { id: 't1', name: 'Grep', input: 'RunTaskButton', inputTruncated: false },
  },
  {
    seq: 3,
    ts: '2026-11-30T09:00:04Z',
    kind: 'tool_result',
    result: {
      toolId: 't1',
      output: LONG_OUTPUT,
      truncated: true,
      totalBytes: 20480,
      isError: false,
    },
  },
  {
    seq: 4,
    ts: '2026-11-30T09:00:10Z',
    kind: 'user_note',
    text: 'Please keep the button the same width for every label.',
  },
  {
    seq: 5,
    ts: '2026-11-30T09:00:12Z',
    kind: 'tool_call',
    tool: { id: 't2', name: 'Bash', input: 'pnpm --dir web test', inputTruncated: false },
  },
  {
    seq: 6,
    ts: '2026-11-30T09:00:40Z',
    kind: 'tool_result',
    result: {
      toolId: 't2',
      output: '1 test failed',
      truncated: false,
      totalBytes: 13,
      isError: true,
    },
  },
  {
    seq: 7,
    ts: '2026-11-30T09:00:50Z',
    kind: 'assistant_text',
    text: 'The test failed because the label is longer than the old button. I fixed the width and ran it again.',
  },
  { seq: 8, ts: '2026-11-30T09:01:00Z', kind: 'status', status: 'turn_ended' },
];

const base: RunLogState = {
  workId: 12,
  events: SAMPLE_EVENTS,
  nextSeq: SAMPLE_EVENTS.length,
  live: true,
  omittedBefore: 0,
  earlierRuns: 0,
  end: null,
  loaded: true,
};

export const LIVE_LOG: RunLogState = base;
/** A live run whose agent is in the middle of a turn: the field offers Stop. */
export const WORKING_LOG: RunLogState = {
  ...base,
  events: SAMPLE_EVENTS.slice(0, -1),
  nextSeq: SAMPLE_EVENTS.length - 1,
};
export const ENDED_LOG: RunLogState = {
  ...base,
  live: false,
  end: { exitCode: 0, endedAt: 1_795_000_000 },
};
export const FAILED_LOG: RunLogState = {
  ...base,
  live: false,
  end: { exitCode: 1, endedAt: 1_795_000_000 },
};
export const LOADING_LOG: RunLogState = { ...base, events: [], nextSeq: 0, loaded: false };

/** Enough events to scroll, for the follow-the-tail stories: `count` steps of text, a call and its result. */
export function manyEvents(count: number, from = 0): LogEvent[] {
  return Array.from({ length: count }, (_, i) => {
    const step = from + i;
    const seq = step * 3;
    return [
      {
        seq,
        kind: 'assistant_text' as const,
        text: `Step ${step + 1}: reading another file and checking how it is used before editing.`,
      },
      {
        seq: seq + 1,
        kind: 'tool_call' as const,
        tool: { id: `m${step}`, name: 'Read', input: `src/file${step}.ts`, inputTruncated: false },
      },
      {
        seq: seq + 2,
        kind: 'tool_result' as const,
        result: {
          toolId: `m${step}`,
          output: 'ok',
          truncated: false,
          totalBytes: 2,
          isError: false,
        },
      },
    ];
  }).flat();
}

/** A conversation with notes in every stage of delivery, for the chat stories. */
export const CHAT_EVENTS: LogEvent[] = [
  { seq: 0, ts: '2026-11-30T09:00:00Z', kind: 'status', status: 'started' },
  { seq: 1, ts: '2026-11-30T09:00:01Z', kind: 'status', status: 'turn_started' },
  {
    seq: 2,
    ts: '2026-11-30T09:00:02Z',
    kind: 'assistant_text',
    text: 'I will start with the **run button**. The plan:\n\n- find where it is drawn\n- make its width fixed\n\nSee `RunTaskButton.tsx`.',
  },
  {
    seq: 3,
    ts: '2026-11-30T09:00:03Z',
    kind: 'tool_call',
    tool: { id: 'c1', name: 'Grep', input: 'RunTaskButton', inputTruncated: false },
  },
  {
    seq: 4,
    ts: '2026-11-30T09:00:04Z',
    kind: 'tool_result',
    result: {
      toolId: 'c1',
      output: 'RunTaskButton.tsx: 3 matches',
      truncated: false,
      totalBytes: 28,
      isError: false,
    },
  },
  {
    seq: 5,
    ts: '2026-11-30T09:00:05Z',
    kind: 'tool_call',
    tool: { id: 'c2', name: 'Bash', input: 'pnpm --dir web test', inputTruncated: false },
  },
  {
    seq: 6,
    ts: '2026-11-30T09:00:20Z',
    kind: 'tool_result',
    result: {
      toolId: 'c2',
      output: '1 test failed',
      truncated: false,
      totalBytes: 13,
      isError: true,
    },
  },
  {
    seq: 7,
    ts: '2026-11-30T09:00:25Z',
    kind: 'user_note',
    text: 'Please keep it small.',
    noteId: 'Q-11',
  },
  {
    seq: 8,
    ts: '2026-11-30T09:00:40Z',
    kind: 'user_note',
    text: 'And add a test.',
    noteId: 'Q-12',
  },
  {
    seq: 9,
    ts: '2026-11-30T09:00:50Z',
    kind: 'assistant_text',
    text: 'Understood. I am writing the test now',
  },
];

/** A picture for the stories: a small drawing served from the page itself. */
export const SAMPLE_IMAGE = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="160" height="100"><rect width="160" height="100" fill="#8aa4d6"/><circle cx="50" cy="45" r="22" fill="#f2d27a"/><path d="M0 100 L60 55 L100 80 L130 60 L160 85 V100Z" fill="#4c6a9c"/></svg>',
)}`;

export const CHAT_NOTES: TaskNote[] = [
  {
    id: 'Q-11',
    body: 'Please keep it small.',
    state: 'acknowledged',
    way: 'live',
    createdAt: '2026-11-30T09:00:25Z',
    deliveredAt: '2026-11-30T09:00:25Z',
    images: [
      { name: 'before.png', url: SAMPLE_IMAGE },
      { name: 'after.png', url: SAMPLE_IMAGE },
    ],
  },
  {
    id: 'Q-12',
    body: 'And add a test.',
    state: 'delivered',
    way: 'live',
    createdAt: '2026-11-30T09:00:40Z',
    deliveredAt: '2026-11-30T09:00:40Z',
    images: [],
  },
  {
    id: 'Q-13',
    body: 'When you are done, summarize the change.',
    state: 'pending',
    way: null,
    createdAt: '2026-11-30T09:00:55Z',
    deliveredAt: null,
    images: [],
  },
];

export const CHAT_LOCALS: LocalNote[] = [
  {
    localId: 'a',
    text: 'Sending this one now.',
    sentAt: 0,
    failure: null,
    noteId: null,
    confirmed: null,
    images: [],
  },
  {
    localId: 'b',
    text: 'This one was refused.',
    sentAt: 0,
    failure: 'The card is Done; it cannot take a note.',
    noteId: null,
    confirmed: null,
    images: [],
  },
];
