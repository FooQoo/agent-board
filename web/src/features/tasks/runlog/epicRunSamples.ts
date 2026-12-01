import type { LogEvent } from './runLogModel';

const section = (seq: number, id: string, card: number, title: string, ts: string): LogEvent => ({
  seq,
  ts,
  kind: 'tool_call',
  tool: {
    id,
    name: 'Agent',
    input: `Card #${card}: ${title}`,
    inputTruncated: false,
    subagent: true,
    cardId: card,
  },
});

/**
 * The log of an epic's parent session: one subagent for each card, each with its own work folded
 * under its call, and the card's report as the call's result. The third card is still going.
 */
export const EPIC_EVENTS: LogEvent[] = [
  { seq: 0, ts: '2026-12-01T01:00:00Z', kind: 'status', status: 'started' },
  {
    seq: 1,
    ts: '2026-12-01T01:00:01Z',
    kind: 'assistant_text',
    text: 'Three cards, in order. I start a subagent for each one.',
  },
  section(2, 'a1', 12, 'Add the column to the table', '2026-12-01T01:00:02Z'),
  {
    seq: 3,
    ts: '2026-12-01T01:00:05Z',
    kind: 'assistant_text',
    text: 'Reading the card and the table code.',
    parentToolId: 'a1',
  },
  {
    seq: 4,
    ts: '2026-12-01T01:00:06Z',
    kind: 'tool_call',
    tool: {
      id: 'b1',
      name: 'Bash',
      input: 'agboard --project Demo show 12',
      inputTruncated: false,
    },
    parentToolId: 'a1',
  },
  {
    seq: 5,
    ts: '2026-12-01T01:00:07Z',
    kind: 'tool_result',
    result: { toolId: 'b1', output: 'card text', truncated: false, totalBytes: 9, isError: false },
    parentToolId: 'a1',
  },
  {
    seq: 6,
    ts: '2026-12-01T01:03:00Z',
    kind: 'tool_result',
    result: {
      toolId: 'a1',
      output: 'DONE 1a2b3c4 Added the column and its test.',
      truncated: false,
      totalBytes: 44,
      isError: false,
    },
  },
  section(7, 'a2', 13, 'Show the column on the board', '2026-12-01T01:03:02Z'),
  {
    seq: 8,
    ts: '2026-12-01T01:03:10Z',
    kind: 'assistant_text',
    text: 'The type check fails and I cannot fix it without the schema.',
    parentToolId: 'a2',
  },
  {
    seq: 9,
    ts: '2026-12-01T01:05:00Z',
    kind: 'tool_result',
    result: {
      toolId: 'a2',
      output: 'FAILED: the schema of the column is not decided.',
      truncated: false,
      totalBytes: 48,
      isError: false,
    },
  },
  section(10, 'a3', 14, 'Write the release note', '2026-12-01T01:05:05Z'),
  {
    seq: 11,
    ts: '2026-12-01T01:05:10Z',
    kind: 'assistant_text',
    text: 'Drafting the note.',
    parentToolId: 'a3',
  },
];
