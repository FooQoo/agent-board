import { describe, expect, it } from 'vitest';
import {
  EMPTY_LOG,
  type LogEvent,
  applyEarlier,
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

describe('the whole history of a card', () => {
  const held = () =>
    applySnapshot(
      EMPTY_LOG,
      { workId: 4, events: [text(20), text(21)], nextSeq: 22, live: false, earlierRuns: 2 },
      false,
    );

  it('keeps how many older runs were not read', () => {
    expect(held().earlierRuns).toBe(2);
  });

  it('puts the events of earlier runs in front, once, and takes the new counts', () => {
    const state = applyEarlier(held(), { events: [text(10), text(11), text(20)], earlierRuns: 1 });
    expect(state.events.map((e) => e.seq)).toEqual([10, 11, 20, 21]);
    expect(state.earlierRuns).toBe(1);
    expect(state.omittedBefore).toBe(0);
    const again = applyEarlier(state, { events: [text(10)], earlierRuns: 1 });
    expect(again.events).toBe(state.events);
  });

  it('carries on from the last event when a new run starts, and forgets the old end', () => {
    const ended = applyEnd(held(), { exitCode: 0, endedAt: 9 });
    const next = applySnapshot(
      ended,
      { workId: 5, events: [text(30)], nextSeq: 31, live: true },
      true,
    );
    expect(next.events.map((e) => e.seq)).toEqual([20, 21, 30]);
    expect(next.workId).toBe(5);
    expect(next.end).toBeNull();
    expect(next.live).toBe(true);
  });

  it('shows a card that never ran as an empty log with no run', () => {
    const state = applySnapshot(EMPTY_LOG, { events: [], nextSeq: 0, live: false }, false);
    expect(state.loaded).toBe(true);
    expect(state.workId).toBeNull();
  });
});
