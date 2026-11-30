import { describe, expect, it } from 'vitest';
import {
  EMPTY_LOG,
  type LogEvent,
  applyEnd,
  applyEvent,
  applyEvents,
  applySnapshot,
} from './runLogModel';

const text = (seq: number): LogEvent => ({ seq, kind: 'assistant_text', text: `t${seq}` });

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
