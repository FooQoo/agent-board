import { describe, expect, it } from 'vitest';
import { AGED_DONE, BOARD, DONE, NOW, WAITING, WORKING, WORKING_UNNAMED } from './fixtures';
import { deal, duration, isAged, layout, parseSnapshot, rowsFor, subagentKinds } from './model';

describe('parseSnapshot', () => {
  it('reads what the server sends and leaves out what it cannot read', () => {
    const read = parseSnapshot({
      now: 9,
      sessions: [
        {
          source: 'claude-code',
          session: 's',
          project: 'app',
          title: null,
          state: 'working',
          reason: 'tool',
          detail: 'Bash',
          agent: null,
          since: 5,
          startedAt: 5,
          subagents: [{ type: 'Explore', since: 6 }, { since: 7 }],
        },
        { source: 'x', session: 's', state: 'sleeping' },
        null,
      ],
    });
    expect(read.now).toBe(9);
    expect(read.sessions).toHaveLength(1);
    expect(read.sessions[0]).toMatchObject({ reason: 'tool', detail: 'Bash', title: null });
    expect(read.sessions[0]?.subagents).toEqual([{ type: 'Explore', since: 6 }]);
    expect(parseSnapshot('nonsense')).toEqual({ now: 0, sessions: [] });
  });
});

describe('layout', () => {
  it('puts the fresh stopped chats first, the first of them alone, and the working ones last', () => {
    const lines = layout(BOARD.sessions, NOW, 1200, 800);
    expect(lines[0]).toEqual({ weight: 6, cards: [WAITING] });
    const stopped = lines.filter((line) => line.weight === 2.6).flatMap((line) => line.cards);
    expect(stopped).toEqual([DONE, AGED_DONE]);
    const working = lines.filter((line) => line.weight === 1.4).flatMap((line) => line.cards);
    expect(working).toEqual([WORKING_UNNAMED, WORKING]);
  });

  it('gives no chat the hero row when every stopped chat is old', () => {
    const lines = layout([AGED_DONE, WORKING], NOW, 1200, 800);
    expect(lines.map((line) => line.weight)).toEqual([2.6, 1.4]);
  });

  it('dims a stopped card after five minutes, never a working one', () => {
    expect(isAged(DONE, NOW)).toBe(false);
    expect(isAged(AGED_DONE, NOW)).toBe(true);
    expect(isAged({ ...WORKING, since: 0 }, NOW)).toBe(false);
  });
});

describe('rows', () => {
  it('chooses the rows that make the text largest', () => {
    expect(rowsFor(1, 1000, 500)).toBe(1);
    expect(rowsFor(4, 400, 1000)).toBe(4);
    expect(rowsFor(4, 2000, 300)).toBe(1);
  });

  it('deals the cards into rows of nearly equal length', () => {
    expect(deal([1, 2, 3, 4, 5], 2)).toEqual([
      [1, 2],
      [3, 4, 5],
    ]);
    expect(deal([], 3)).toEqual([]);
  });
});

describe('words', () => {
  it('splits a duration for the words of a language', () => {
    expect(duration(59_999)).toEqual({ unit: 'seconds', count: 59 });
    expect(duration(5 * 60_000)).toEqual({ unit: 'minutes', count: 5 });
    expect(duration(125 * 60_000)).toEqual({ unit: 'hours', hours: 2, minutes: 5 });
    expect(duration(-1)).toEqual({ unit: 'seconds', count: 0 });
  });

  it('counts the subagents by kind', () => {
    expect(subagentKinds(WORKING)).toEqual([
      ['Explore', 2],
      ['Plan', 1],
    ]);
  });
});
