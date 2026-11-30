import type { LogEvent } from './runLogModel';

/** A deterministic output of about `bytes` bytes, in lines like a search tool prints them. */
function outputOf(bytes: number, salt: number): string {
  const lines: string[] = [];
  let size = 0;
  for (let i = 0; size < bytes; i++) {
    const line = `src/features/area${salt % 17}/module${i}.tsx:${(i * 7 + salt) % 400}: const value${i} = compute(${salt}, ${i});`;
    lines.push(line);
    size += line.length + 1;
  }
  return lines.join('\n');
}

/**
 * A realistic long run of `count` events: text, then tool calls with their results (most outputs
 * are short, one pair in twelve has about 9 KB), a note now and then, and the status events a run
 * has. For the heavy-run stories and the measurements.
 */
export function realisticEvents(count: number): LogEvent[] {
  const events: LogEvent[] = [
    { seq: 0, ts: '2026-11-30T09:00:00Z', kind: 'status', status: 'started' },
  ];
  let pair = 0;
  while (events.length < count) {
    const seq = events.length;
    const ts = new Date(Date.UTC(2026, 10, 30, 9, 0, 0) + seq * 1500).toISOString();
    if (pair % 4 === 0) {
      events.push({
        seq,
        ts,
        kind: 'assistant_text',
        text: `Step ${pair + 1}: reading the next file and checking how it is used before I edit it, so that the change stays small.`,
      });
    } else if (pair % 40 === 39) {
      events.push({
        seq,
        ts,
        kind: 'user_note',
        text: 'Please keep the change small and add a test.',
      });
    } else if (pair % 97 === 96) {
      events.push({ seq, ts, kind: 'status', status: 'turn_ended' });
    } else {
      const id = `t${pair}`;
      events.push({
        seq,
        ts,
        kind: 'tool_call',
        tool: {
          id,
          name: pair % 3 === 0 ? 'Bash' : 'Grep',
          input: `pnpm --dir web exec vitest run src/features/area${pair % 17}/module${pair}.test.tsx --reporter=verbose`,
          inputTruncated: false,
        },
      });
      if (events.length < count) {
        const big = pair % 12 === 1;
        events.push({
          seq: seq + 1,
          ts,
          kind: 'tool_result',
          result: {
            toolId: id,
            output: big ? outputOf(9000, pair) : outputOf(60 + (pair % 5) * 120, pair),
            truncated: big,
            totalBytes: big ? 40_000 : 400,
            isError: pair % 29 === 28,
          },
        });
      }
    }
    pair++;
  }
  return events;
}
