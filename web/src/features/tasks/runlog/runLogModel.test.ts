import { describe, expect, it } from 'vitest';
import {
  EMPTY_LOG,
  NO_ROWS,
  type LogEvent,
  applyEnd,
  applyEvent,
  applyEvents,
  applySnapshot,
  buildRows,
  extendRows,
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

  it('adds only the new events when the events grew, and keeps the other rows as they are', () => {
    const first = [text(0), call(1, 'a'), text(2)];
    const before = extendRows(NO_ROWS, first);
    const grown = [...first, result(3, 'a'), text(4)];
    const after = extendRows(before, grown);
    expect(after.rows.map((r) => r.type)).toEqual(['text', 'tool', 'text', 'text']);
    expect(after.rows[0]).toBe(before.rows[0]);
    expect(after.rows[2]).toBe(before.rows[2]);
    // The call got its result: a new row object, so the row draws again.
    expect(after.rows[1]).not.toBe(before.rows[1]);
    const tool = after.rows[1];
    expect(tool?.type === 'tool' && tool.result?.seq).toBe(3);
    // The earlier state is not changed.
    const old = before.rows[1];
    expect(old?.type === 'tool' && old.result).toBeNull();
    expect(after.rows.map((r) => r.event.seq)).toEqual(buildRows(grown).map((r) => r.event.seq));
  });

  it('builds again when the events are not an extension of the ones held', () => {
    const before = extendRows(NO_ROWS, [text(0), text(1)]);
    const after = extendRows(before, [text(5), text(6), text(7)]);
    expect(after.rows.map((r) => r.event.seq)).toEqual([5, 6, 7]);
  });
});

describe('applyEvents', () => {
  it('adds a batch in order and skips events already held', () => {
    const state = applySnapshot(
      EMPTY_LOG,
      { workId: 1, events: [text(0), text(1)], nextSeq: 2, live: true },
      false,
    );
    const next = applyEvents(state, [text(3), text(2), text(1), text(3)]);
    expect(next.events.map((e) => e.seq)).toEqual([0, 1, 2, 3]);
    expect(next.nextSeq).toBe(4);
    expect(applyEvents(next, [text(2)])).toBe(next);
  });
});
