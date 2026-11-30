import { describe, expect, it } from 'vitest';
import {
  EMPTY_LOG,
  type LogEvent,
  applyEnd,
  applyEvent,
  applySnapshot,
  buildRows,
} from './runLogModel';

const text = (seq: number): LogEvent => ({ seq, kind: 'assistant_text', text: `t${seq}` });
const call = (seq: number, id: string): LogEvent => ({
  seq,
  kind: 'tool_call',
  tool: { id, name: 'Bash', input: 'ls', inputTruncated: false },
});
const result = (seq: number, toolId: string): LogEvent => ({
  seq,
  kind: 'tool_result',
  result: { toolId, output: 'ok', truncated: false, totalBytes: 2, isError: false },
});

describe('run log state', () => {
  it('takes the first snapshot as it is and then adds events once', () => {
    let state = applySnapshot(
      EMPTY_LOG,
      { workId: 3, events: [text(0), text(1)], nextSeq: 2, live: true, omittedBefore: 5 },
      false,
    );
    expect(state.loaded).toBe(true);
    expect(state.omittedBefore).toBe(5);
    state = applyEvent(state, text(2));
    state = applyEvent(state, text(2));
    state = applyEvent(state, text(1));
    expect(state.events.map((e) => e.seq)).toEqual([0, 1, 2]);
    expect(state.nextSeq).toBe(3);
  });

  it('adds only the newer events of a snapshot that answers a reconnect', () => {
    const first = applySnapshot(
      EMPTY_LOG,
      { workId: 3, events: [text(0), text(1)], nextSeq: 2, live: true, omittedBefore: 4 },
      false,
    );
    const again = applySnapshot(
      first,
      { workId: 3, events: [text(1), text(2)], nextSeq: 3, live: true },
      true,
    );
    expect(again.events.map((e) => e.seq)).toEqual([0, 1, 2]);
    expect(again.omittedBefore).toBe(4);
  });

  it('marks the run ended', () => {
    const state = applyEnd(EMPTY_LOG, { exitCode: 1, endedAt: 9 });
    expect(state.live).toBe(false);
    expect(state.end).toEqual({ exitCode: 1, endedAt: 9 });
  });
});

describe('buildRows', () => {
  it('pairs a result with its call and keeps an orphan result as its own row', () => {
    const rows = buildRows([text(0), call(1, 'a'), result(2, 'a'), result(3, 'zzz')]);
    expect(rows.map((r) => r.type)).toEqual(['text', 'tool', 'result']);
    const tool = rows[1];
    expect(tool?.type === 'tool' && tool.result?.seq).toBe(2);
  });
});
