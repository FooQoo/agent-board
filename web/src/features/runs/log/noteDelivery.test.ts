import { describe, expect, it } from 'vitest';
import { NO_ITEMS, extendConversation } from './conversationModel';
import { type Bubble, type ChatRow, type LocalNote, joinNotes, stageOf } from './noteDelivery';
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
const local = (localId: string, body: string, extra: Partial<LocalNote> = {}): LocalNote => ({
  localId,
  text: body,
  sentAt: T0,
  failure: null,
  noteId: null,
  confirmed: null,
  images: [],
  ...extra,
});
const picture = (name: string) => ({ name, url: `blob:${name}` });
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
      [local('a', 'now', { failure: null, noteId: null })],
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
        local('a', 'bad', { failure: 'The card is Done.', noteId: null }),
        local('b', 'stored', { failure: 'No session.', noteId: 'Q-9' }),
      ],
      T0,
    );
    expect(bubbles(rows).map((b) => [b.stage, b.failure])).toEqual([
      ['failed', 'The card is Done.'],
      ['queued', 'No session.'],
    ]);
  });
});

describe('joinNotes with a note this browser sends', () => {
  const sent = local('a', 'go', { images: [picture('a.png')] });
  const answered = { ...sent, noteId: 'Q-20', confirmed: 'live' as const };
  const event = noteEvent(1, 2, 'go', 'Q-20');
  const listed = note('Q-20', 'go', 1, {
    state: 'delivered',
    way: 'live',
    images: [picture('stored.png')],
  });
  const shape = (rows: ChatRow[]) => bubbles(rows).map((b) => [b.stage, b.images.length]);

  it('shows one bubble that leaves "sending" for good, whatever news arrives first', () => {
    // The log, then the answer, then the list.
    const logFirst = [
      joinNotes(items([text(0, 0)]), [], [sent], T0),
      joinNotes(items([text(0, 0), event]), [], [sent], T0),
      joinNotes(items([text(0, 0), event]), [], [answered], T0),
      joinNotes(items([text(0, 0), event]), [listed], [answered], T0),
      joinNotes(items([text(0, 0), event]), [listed], [], T0),
    ];
    expect(logFirst.map(shape)).toEqual([
      [['sending', 1]],
      [['live', 1]],
      [['live', 1]],
      [['live', 1]],
      [['live', 1]],
    ]);
    // The answer, then the list, then the log.
    const answerFirst = [
      joinNotes(items([text(0, 0)]), [], [answered], T0),
      joinNotes(items([text(0, 0)]), [listed], [answered], T0),
      joinNotes(items([text(0, 0), event]), [listed], [answered], T0),
    ];
    expect(answerFirst.map(shape)).toEqual([[['live', 1]], [['live', 1]], [['live', 1]]]);
    // The list, read again by a change on the board, before the answer.
    const pending = note('Q-20', 'go', 1);
    expect(shape(joinNotes(items([text(0, 0)]), [pending], [sent], T0))).toEqual([['queued', 1]]);
  });

  it('keeps two notes with the same text apart, each with its own stage and pictures', () => {
    const first = local('a', 'same', { images: [picture('1.png')] });
    const second = local('b', 'same', { images: [picture('2.png'), picture('3.png')] });
    // Both are still being sent: the log takes them in the order they were sent.
    const before = joinNotes(
      items([noteEvent(0, 1, 'same', 'Q-1'), noteEvent(1, 2, 'same', 'Q-2')]),
      [],
      [first, second],
      T0,
    );
    expect(shape(before)).toEqual([
      ['live', 1],
      ['live', 2],
    ]);
    // Once answered, each id names its own note, even when only the second has reached the log.
    const after = joinNotes(
      items([noteEvent(1, 2, 'same', 'Q-2')]),
      [],
      [
        { ...first, noteId: 'Q-1', confirmed: 'queued' },
        { ...second, noteId: 'Q-2', confirmed: 'live' },
      ],
      T0,
    );
    expect(bubbles(after).map((b) => [b.stage, b.images.map((i) => i.name)])).toEqual([
      ['live', ['2.png', '3.png']],
      ['queued', ['1.png']],
    ]);
  });

  it('does not take an earlier note with the same text for one being sent', () => {
    const old = noteEvent(0, 1, 'ok', 'Q-1');
    const rows = joinNotes(items([old]), [], [local('a', 'ok', { sentAt: T0 + 3_600_000 })], T0);
    expect(bubbles(rows).map((b) => b.stage)).toEqual(['live', 'sending']);
  });

  it('shows a note sent again once, in place of the stored one being taken back', () => {
    const retrying = local('a', 'stored', { noteId: 'Q-9' });
    const rows = joinNotes(items([]), [note('Q-9', 'stored', 1)], [retrying], T0);
    expect(bubbles(rows).map((b) => [b.stage, b.localId])).toEqual([['sending', 'a']]);
  });
});
