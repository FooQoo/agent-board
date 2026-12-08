import { describe, expect, it } from 'vitest';
import { NO_ITEMS, extendConversation } from './conversationModel';
import { type Bubble, type ChatRow, joinNotes, stageOf } from './noteDelivery';
import type { LogEvent } from './runLogModel';
import type { TaskNote } from './taskNotes';

const T0 = Date.parse('2026-11-30T10:00:00Z');
const at = (seconds: number) => new Date(T0 + seconds * 1000).toISOString();

const text = (seq: number, seconds: number): LogEvent => ({
  seq,
  ts: at(seconds),
  kind: 'assistant_text',
  text: `t${seq}`,
});
const noteEvent = (seq: number, seconds: number, body: string, noteId?: string): LogEvent => ({
  seq,
  ts: at(seconds),
  kind: 'user_note',
  text: body,
  noteId,
});
const note = (
  id: string,
  body: string,
  seconds: number,
  extra: Partial<TaskNote> = {},
): TaskNote => ({
  id,
  body,
  state: 'pending',
  way: null,
  createdAt: at(seconds),
  deliveredAt: null,
  images: [],
  ...extra,
});
const items = (events: LogEvent[]) => extendConversation(NO_ITEMS, events).items;
const bubbles = (rows: ChatRow[]) => rows.filter((r): r is Bubble => r.type === 'bubble');

describe('stageOf', () => {
  it('names the stage by the state and the way', () => {
    expect(stageOf(note('Q-1', 'a', 0))).toBe('queued');
    expect(stageOf(note('Q-1', 'a', 0, { state: 'delivered', way: 'live' }))).toBe('live');
    expect(stageOf(note('Q-1', 'a', 0, { state: 'delivered', way: 'resume' }))).toBe('resume');
    expect(stageOf(note('Q-1', 'a', 0, { state: 'delivered', way: null }))).toBe('delivered');
    expect(stageOf(note('Q-1', 'a', 0, { state: 'acknowledged', way: 'live' }))).toBe('seen');
  });
});

describe('joinNotes', () => {
  it('gives a note event the delivery of the note with its id', () => {
    const rows = joinNotes(
      items([text(0, 0), noteEvent(1, 5, 'go', 'Q-7'), text(2, 9)]),
      [note('Q-7', 'go', 5, { state: 'acknowledged', way: 'live' })],
      [],
      T0,
    );
    expect(rows.map((r) => r.type)).toEqual(['message', 'bubble', 'message']);
    expect(bubbles(rows)[0]).toMatchObject({ noteId: 'Q-7', stage: 'seen', text: 'go', key: 'e1' });
  });

  it('matches an older log, which has no ids, by text and order', () => {
    const rows = joinNotes(
      items([noteEvent(0, 1, 'same'), noteEvent(1, 2, 'same'), noteEvent(2, 3, 'other')]),
      [
        note('Q-1', 'same', 1, { state: 'acknowledged', way: 'live' }),
        note('Q-2', 'same', 2, { state: 'delivered', way: 'live' }),
        note('Q-3', 'other', 3, { state: 'delivered', way: 'hook' }),
      ],
      [],
      T0,
    );
    expect(bubbles(rows).map((b) => [b.noteId, b.stage])).toEqual([
      ['Q-1', 'seen'],
      ['Q-2', 'live'],
      ['Q-3', 'hook'],
    ]);
  });

  it('shows a note the log lacks as live when its delivery is unknown', () => {
    const rows = joinNotes(items([noteEvent(0, 1, 'x', 'Q-gone')]), [], [], T0);
    expect(bubbles(rows)[0]?.stage).toBe('live');
  });

  it('shows a note the list lacks, such as one sent to a plan, by the way the log names', () => {
    const resumed: LogEvent = { ...noteEvent(0, 1, 'go on'), noteWay: 'resume' };
    const rows = joinNotes(items([resumed]), [], [], T0);
    expect(bubbles(rows)[0]).toMatchObject({ text: 'go on', stage: 'resume' });
  });

  it('puts a waiting note after the last event and the notes being sent after that', () => {
    const rows = joinNotes(
      items([text(0, 0), text(1, 3)]),
      [note('Q-4', 'wait', 40)],
      [{ localId: 'a', text: 'now', failure: null, noteId: null, images: [] }],
      T0,
    );
    expect(rows.map((r) => (r.type === 'bubble' ? r.stage : r.type))).toEqual([
      'message',
      'queued',
      'sending',
    ]);
  });

  it('keeps a note handed over by a resume among the events by its time, and drops an old one', () => {
    const rows = joinNotes(
      items([text(0, 10), text(1, 20)]),
      [
        note('Q-5', 'resume me', 8, { state: 'delivered', way: 'resume' }),
        note('Q-6', 'long ago', -3600, { state: 'acknowledged', way: 'live' }),
        note('Q-8', 'late', 30, { state: 'delivered', way: 'hook' }),
      ],
      [],
      T0,
    );
    expect(rows.map((r) => (r.type === 'bubble' ? r.noteId : r.type))).toEqual([
      'Q-5',
      'message',
      'Q-8',
    ]);
  });

  it('shows a failed note, and a refused hand-over once in place of the stored note', () => {
    const rows = joinNotes(
      items([]),
      [note('Q-9', 'stored', 1)],
      [
        { localId: 'a', text: 'bad', failure: 'The card is Done.', noteId: null, images: [] },
        { localId: 'b', text: 'stored', failure: 'No session.', noteId: 'Q-9', images: [] },
      ],
      T0,
    );
    expect(bubbles(rows).map((b) => [b.stage, b.failure])).toEqual([
      ['failed', 'The card is Done.'],
      ['queued', 'No session.'],
    ]);
  });
});
